// Windows 发行版隐藏控制台窗口
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

// FRUBench 二进制入口，委托给库的 run()。
fn main() {
    frubench_lib::run();
}
