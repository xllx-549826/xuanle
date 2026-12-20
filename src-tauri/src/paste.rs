//! 模拟 Ctrl+V 按键（SendInput），把剪贴板内容粘贴进目标窗口

use enigo::{Direction, Enigo, Key, Keyboard, Settings};

pub fn send_ctrl_v() {
    // 等窗口隐藏、焦点归还后再发按键
    std::thread::sleep(std::time::Duration::from_millis(80));
    let Ok(mut enigo) = Enigo::new(&Settings::default()) else {
        return;
    };
    let _ = enigo.key(Key::Control, Direction::Press);
    let _ = enigo.key(Key::Unicode('v'), Direction::Click);
    let _ = enigo.key(Key::Control, Direction::Release);
}
