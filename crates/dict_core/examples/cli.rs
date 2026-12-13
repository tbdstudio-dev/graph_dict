use anyhow::Result;
use dict_core::{DictGraph, SentenceTokenNode};
use std::io::{self, Write};
use std::time::{Duration, Instant};
use tracing::Level;
use tracing_subscriber::fmt::format::FmtSpan;

/// 共用樹狀顯示：印出句子或詞義展開後的星狀單字節點
fn print_token_tree(title: &str, id: i64, elapsed: Duration, tokens: Vec<SentenceTokenNode>) {
    println!("\n{} #{} 星狀單字展開（耗時: {:?}）：", title, id, elapsed);
    let total = tokens.len();
    for (i, token) in tokens.into_iter().enumerate() {
        let branch = if i + 1 == total { "└─" } else { "├─" };
        let first_g = token
            .glosses
            .first()
            .map(|s| s.as_str())
            .unwrap_or("(無釋義)");
        let extra = if token.glosses.len() > 1 {
            format!(" (+{}義)", token.glosses.len() - 1)
        } else {
            String::new()
        };
        println!(
            "   {} [{}] {:<14} : {}{}",
            branch, token.index, token.word, first_g, extra
        );
    }
    println!();
}

fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_max_level(Level::INFO)
        .with_span_events(FmtSpan::CLOSE)
        .with_target(false)
        .init();

    // 支援命令列傳入測試資料庫路徑（例如：-- dictionary_graph_test.db），預設開啟正式庫
    let db_path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "dictionary_graph.db".to_string());

    println!("⏳ 正在開啟圖形資料庫 {} ...", db_path);
    let graph = DictGraph::open_sqlite(&db_path)?;

    println!("✅ 載入完成！支援指令：");
    println!(
        "   • 輸入單字（例如 apple）                  ➔ 極速查詢單字卡片、音標、詞義與純造句列表"
    );
    println!("   • 輸入 /expand <sent_id>（例如 /expand 1024） ➔ 按需展開單一句子的星狀單字解析");
    println!(
        "   • 輸入 /sense <sense_id>（例如 /sense 5472）  ➔ 按需展開單一詞義解釋的星狀單字解析"
    );
    println!("   • 輸入 /co <單字>（例如 /co apple）       ➔ 按需計算該單字的 2-Hop 共現鄰居星系");
    println!("   • 輸入 /path 詞A 詞B（例如 /path apple pie） ➔ 計算兩單字最短語意路徑");
    println!("   • 輸入 exit                               ➔ 離開程式\n");

    loop {
        print!("🔍 > ");
        io::stdout().flush()?;

        let mut input = String::new();
        io::stdin().read_line(&mut input)?;
        let line = input.trim();

        if line.is_empty() {
            continue;
        }
        if line.eq_ignore_ascii_case("exit") {
            break;
        }

        // 指令模式 1：按需展開單一句子的星狀單字節點（模擬畫布點擊句子）
        if let Some(rest) = line.strip_prefix("/expand ") {
            if let Ok(sent_id) = rest.trim().parse::<i64>() {
                let start = Instant::now();
                let tokens = graph.expand_sentence_words(sent_id)?;
                if tokens.is_empty() {
                    println!("❌ 找不到 sent_id = {} 的單字解析資料。\n", sent_id);
                } else {
                    print_token_tree("🧩 句子", sent_id, start.elapsed(), tokens);
                }
            } else {
                println!("⚠️ 格式錯誤，請輸入數字 ID，例如：/expand 1024\n");
            }
            continue;
        }

        // 指令模式 2：按需展開單一詞義解釋的星狀單字節點（模擬畫布點擊詞義）
        if let Some(rest) = line.strip_prefix("/sense ") {
            if let Ok(sense_id) = rest.trim().parse::<i64>() {
                let start = Instant::now();
                let tokens = graph.expand_sense_words(sense_id)?;
                if tokens.is_empty() {
                    println!("❌ 找不到 sense_id = {} 的單字解析資料。\n", sense_id);
                } else {
                    print_token_tree("📖 詞義", sense_id, start.elapsed(), tokens);
                }
            } else {
                println!("⚠️ 格式錯誤，請輸入數字 ID，例如：/sense 5472\n");
            }
            continue;
        }

        // 指令模式 3：按需計算單字的 2-Hop 共現星系
        if let Some(rest) = line.strip_prefix("/co ") {
            let word = rest.trim();
            if !word.is_empty() {
                let start = Instant::now();
                let neighbors = graph.get_cooccurrence_neighbors(word, 12)?;
                if neighbors.is_empty() {
                    println!("❌ 找不到「{}」的共現鄰居。\n", word);
                } else {
                    println!(
                        "\n🌐 「{}」的造句共現星系（耗時: {:?}）：",
                        word,
                        start.elapsed()
                    );
                    let co: Vec<String> = neighbors
                        .into_iter()
                        .map(|(w, freq)| format!("{} ({}次)", w, freq))
                        .collect();
                    println!("   {}\n", co.join("  •  "));
                }
            } else {
                println!("⚠️ 格式錯誤，請輸入：/co 單字\n");
            }
            continue;
        }

        // 指令模式 4：計算兩單字間的最短路徑
        if let Some(rest) = line.strip_prefix("/path ") {
            let parts: Vec<&str> = rest.split_whitespace().collect();
            if parts.len() == 2 {
                let start = Instant::now();
                println!("🧭 正在計算「{}」➔「{}」的最短路徑...", parts[0], parts[1]);
                let path = graph.find_shortest_path(parts[0], parts[1])?;
                if path.is_empty() {
                    println!("❌ 找不到連接路徑。\n");
                } else {
                    println!(
                        "✨ 找到路徑（耗時 {:?}）：{}\n",
                        start.elapsed(),
                        path.join(" ➔ ")
                    );
                }
            } else {
                println!("⚠️ 格式錯誤，請輸入：/path 單字A 單字B\n");
            }
            continue;
        }

        // 指令模式 5：極速查詢單字基礎圖譜卡片
        let start = Instant::now();
        match graph.get_word_card(line, false)? {
            Some(card) => {
                println!("\n==================================================");
                println!(
                    "📖 {}  |  US: {} (KK: {})  |  UK: {}  (耗時: {:?})",
                    card.word,
                    card.ipa_us.as_deref().unwrap_or("-"),
                    card.kk_us.as_deref().unwrap_or("-"),
                    card.ipa_uk.as_deref().unwrap_or("-"),
                    start.elapsed()
                );
                println!("--------------------------------------------------");

                for (i, s) in card.senses.iter().enumerate() {
                    println!(
                        "  {}. [{} | {}] {}  (sense_id: {})",
                        i + 1,
                        s.pos,
                        s.lang_code,
                        s.gloss,
                        s.sense_id
                    );

                    for ex in &s.examples {
                        println!("      💬 [#{}] \"{}\"", ex.sent_id, ex.text);
                    }

                    if !s.relations.is_empty() {
                        let rels: Vec<String> = s
                            .relations
                            .iter()
                            .take(6)
                            .map(|(r, w)| format!("{}: {}", r, w))
                            .collect();
                        println!("      🔗 {}", rels.join(", "));
                    }
                }
                println!("==================================================\n");
            }
            None => println!("❌ 資料庫中找不到單字「{}」\n", line),
        }
    }

    Ok(())
}
