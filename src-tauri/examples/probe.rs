//! 划词取文本诊断工具：cargo run --release --example probe
//! 先在别的窗口选中一段英文，再运行本程序，观察每一步输出。

use light_translate_lib::selection;

fn main() {
    println!("[probe] 1. UIA 路径测试...");
    match selection::debug_uia() {
        Ok(t) => println!("[probe] UIA 返回: {t:?}"),
        Err(e) => println!("[probe] UIA 失败: {e}"),
    }
    println!("[probe] 2. 剪贴板路径测试（会模拟 Ctrl+C）...");
    match selection::debug_clipboard() {
        Ok(t) => println!("[probe] 剪贴板返回: {t:?}"),
        Err(e) => println!("[probe] 剪贴板失败: {e}"),
    }
    println!("[probe] 完成");
}
