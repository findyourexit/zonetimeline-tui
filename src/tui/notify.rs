//! Getting the user's attention outside the window: the terminal bell and desktop
//! notifications.

use std::io::{Write, stdout};
use std::process::{Command, Stdio};
use std::thread;

/// Ring the terminal's bell, which it may show or sound as it likes.
pub fn bell() {
    let mut stdout = stdout().lock();
    let _ = stdout.write_all(b"\x07").and_then(|()| stdout.flush());
}

/// Show `text` as a desktop notification. Returns whether the program for it started.
pub fn desktop(text: &str) -> bool {
    let child = command(text)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
    match child {
        Ok(mut child) => {
            // Wait for it, so that no finished process is left behind.
            thread::spawn(move || child.wait());
            true
        }
        Err(_) => false,
    }
}

/// The text is always passed as data, never as part of a script.
#[cfg(target_os = "macos")]
fn command(text: &str) -> Command {
    let mut command = Command::new("osascript");
    for line in [
        "on run argv",
        "display notification (item 1 of argv) with title \"ztl\"",
        "end run",
    ] {
        command.args(["-e", line]);
    }
    command.args(["--", text]);
    command
}

#[cfg(windows)]
fn command(text: &str) -> Command {
    // Windows only shows notifications from registered apps, so borrow PowerShell's.
    const SCRIPT: &str = r#"
$m = [Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType = WindowsRuntime]
$x = $m::GetTemplateContent([Windows.UI.Notifications.ToastTemplateType]::ToastText02)
$t = $x.GetElementsByTagName('text')
$t.Item(0).AppendChild($x.CreateTextNode('ztl')) > $null
$t.Item(1).AppendChild($x.CreateTextNode($env:ZTL_ALERT)) > $null
$app = '{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\WindowsPowerShell\v1.0\powershell.exe'
$m::CreateToastNotifier($app).Show([Windows.UI.Notifications.ToastNotification]::new($x))
"#;
    let mut command = Command::new("powershell");
    command
        .args(["-NoProfile", "-NonInteractive", "-Command", SCRIPT])
        .env("ZTL_ALERT", text);
    command
}

#[cfg(not(any(target_os = "macos", windows)))]
fn command(text: &str) -> Command {
    let mut command = Command::new("notify-send");
    command.args(["--", "ztl", text]);
    command
}
