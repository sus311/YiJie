//! Run via cargo run --release --example offline_smoke.
use std::path::PathBuf;
use std::time::Instant;
use light_translate_lib::offline_mt::{self, SourceLanguage};

fn main() {
    env_logger();
    let resources = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("data")
        .canonicalize()
        .expect("bundled translation resources");
    let cases = [
        ("apple", &["苹果"][..]),
        ("give up", &["放弃"][..]),
        ("The update takes effect after you restart the computer.", &["重", "启动", "生效"][..]),
        ("I did not send the email. Please check the draft before noon.", &["邮件", "中午", "草稿"][..]),
        ("请在周五下午三点前提交报告。", &["Friday", "report", "3"][..]),
        ("Please turn off the lights.\n\nThe update takes effect after you restart the computer.", &["灯", "\n\n", "生效"][..]),
    ];
    for (text, expected) in cases {
        let start = Instant::now();
        let output = offline_mt::translate_sync(Some(resources.clone()), text, SourceLanguage::Auto)
            .unwrap_or_else(|e| panic!("Unable to translate {text}: {e}"));
        println!("{text} => {output} ({} ms)", start.elapsed().as_millis());
        assert!(expected.iter().all(|word| output.contains(word)), "Unexpected translation: {output}");
    }
    offline_mt::unload();

    let japanese = offline_mt::translate_sync(Some(resources), "明日は雨が降るので、傘を持って行ってください。", SourceLanguage::Auto);
    let message = japanese.expect_err("日语应被拒绝").to_string();
    println!("日语输入 => {message}");
    assert!(message.contains("英语和中文"), "Unexpected message: {message}");
    offline_mt::unload();
}

fn env_logger() {
    // 把 log 输出到 stderr，便于观察加载/卸载日志
    struct Simple;
    impl log::Log for Simple {
        fn enabled(&self, _: &log::Metadata) -> bool {
            true
        }
        fn log(&self, record: &log::Record) {
            eprintln!("[{}] {}", record.level(), record.args());
        }
        fn flush(&self) {}
    }
    let _ = log::set_boxed_logger(Box::new(Simple)).map(|()| log::set_max_level(log::LevelFilter::Info));
}
