use anyhow::Result;
use dict_core::DictGraph;
use std::io::{self, Write};
use std::time::Instant;

fn main() -> Result<()> {
    println!("⏳ 正在開啟圖形資料庫 dictionary_graph.db ...");
    let graph = DictGraph::open_sqlite("dictionary_graph.db")?;

    println!("✅ 載入完成！支援指令：");
    println!(
        "   • 輸入單字（例如 app）                  ➔ 查詢卡片、KK音標、造句逐詞首義與共現星系"
    );
    println!("   • 輸入 /path 詞A 詞B（例如 /path apple pie） ➔ 計算兩單字最短語意路徑");
    println!("   • 輸入 exit                           ➔ 離開程式\n");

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

        // 指令模式 1：計算兩單字間的最短路徑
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

        // 指令模式 2：查詢單字完整圖譜卡片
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
                    println!("  {}. [{} | {}] {}", i + 1, s.pos, s.lang_code, s.gloss);

                    for ex in &s.examples {
                        println!("      💬 \"{}\"", ex.text);

                        // 過濾出有解釋的單字，逐行縮排印出
                        let valid_notes: Vec<_> = ex
                            .word_glosses
                            .iter()
                            .filter_map(|(idx, w, glosses)| {
                                let first_g = glosses.first()?;
                                Some((idx, w, first_g, glosses.len()))
                            })
                            .collect();

                        let total = valid_notes.len();
                        for (n_i, (idx, w, first_g, total_senses)) in
                            valid_notes.into_iter().enumerate()
                        {
                            let branch = if n_i + 1 == total { "└─" } else { "├─" };
                            let extra = if total_senses > 1 {
                                format!(" (+{}義)", total_senses - 1)
                            } else {
                                String::new()
                            };
                            println!(
                                "         {} [{}] {:<12} : {}{}",
                                branch, idx, w, first_g, extra
                            );
                        }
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

                if !card.co_occurring_words.is_empty() {
                    println!("--------------------------------------------------");
                    println!("🌐 造句共現單字星系 (2-Hop 共享例句權重)：");
                    let co: Vec<String> = card
                        .co_occurring_words
                        .iter()
                        .map(|(w, freq)| format!("{} ({}次)", w, freq))
                        .collect();
                    println!("   {}", co.join("  •  "));
                }
                println!("==================================================\n");
            }
            None => println!("❌ 資料庫中找不到單字「{}」\n", line),
        }
    }

    Ok(())
}
