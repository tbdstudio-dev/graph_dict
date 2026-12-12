#[derive(Clone, Copy)]
pub enum Accent {
    Us,
    Uk,
}

/// 統一發音入口（目前使用瀏覽器內建 Web Speech API，未來無痛切換為後端 /api/tts）
pub fn speak(text: &str, accent: Accent) {
    let Some(window) = web_sys::window() else {
        return;
    };
    let Ok(synth) = window.speech_synthesis() else {
        return;
    };

    // 如果正在朗讀上一句，先中斷避免重疊
    synth.cancel();

    let Ok(utterance) = web_sys::SpeechSynthesisUtterance::new_with_text(text) else {
        return;
    };

    match accent {
        Accent::Us => utterance.set_lang("en-US"),
        Accent::Uk => utterance.set_lang("en-GB"),
    }
    utterance.set_rate(0.95); // 稍微放慢一點點，聽單字與例句更清晰

    synth.speak(&utterance);
}
