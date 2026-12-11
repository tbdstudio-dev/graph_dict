/// 將標準美式國際音標 (IPA) 轉換為台灣慣用的 KK 音標格式
pub fn ipa_to_kk(ipa: &str) -> String {
    let mut s = ipa.trim().to_string();

    // 1. 替換外框括號：/ ... / ➔ [ ... ]
    if s.starts_with('/') && s.ends_with('/') && s.len() >= 2 {
        s = format!("[{}]", &s[1..s.len() - 1]);
    }

    // 2. 替換重音符號與核心母音差異（注意順序：先處理雙字元長音與雙母音）
    let replacements = [
        ("ˈ", "ˋ"),   // 主重音
        ("ˌ", "͵"),   // 次重音
        ("iː", "i"),  // 長音 i
        ("uː", "u"),  // 長音 u
        ("ɑː", "ɑ"),  // 長音 a
        ("ɔː", "ɔ"),  // 長音 o
        ("ɜːr", "ɝ"), // 重音捲舌母音
        ("ɝː", "ɝ"),
        ("ər", "ɚ"), // 輕音捲舌母音
        ("eɪ", "e"), // 雙母音 e
        ("oʊ", "o"), // 雙母音 o
        ("ɡ", "g"),  // IPA 單環 g 轉標準字母 g
    ];

    for (from, to) in replacements {
        s = s.replace(from, to);
    }

    // 3. 處理短音 e（在閉音節常見寫法如 /bed/ ➔ [bɛd]）
    // 保留雙母音 [eɪ] 已轉成的 [e]，將其餘獨立短音 e 替換為 ɛ
    // （實務上簡單處理：若原字串不含 eɪ，直接將 e 轉 ɛ）
    if !ipa.contains("eɪ") {
        s = s.replace('e', "ɛ");
    }

    s
}
