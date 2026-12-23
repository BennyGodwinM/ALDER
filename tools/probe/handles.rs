// Temporary: which ways of starting a program on Windows hand it the parent's open sockets?
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::process::Command;
use std::time::Duration;

fn launch(mech: &str, args: &str) {
    let exe = std::env::current_exe().unwrap();
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        match mech {
            "direct" => {
                Command::new(&exe).args(args.split(' ')).spawn().unwrap();
            }
            "startb" | "startw" => {
                let b = if mech == "startb" { "/B " } else { "" };
                let mut c = Command::new("cmd");
                c.env("P", &exe);
                c.raw_arg(format!(r#"/d /v:off /c start "" {b}"%P%" {args}"#));
                c.creation_flags(0x0800_0000);
                c.spawn().unwrap();
            }
            "ps" => {
                let mut c = Command::new("powershell");
                c.env("P", &exe);
                c.args(["-NoProfile", "-NonInteractive", "-Command"]);
                c.arg(format!("Start-Process -FilePath $env:P -ArgumentList '{args}' -WindowStyle Hidden"));
                c.creation_flags(0x0800_0000);
                c.status().unwrap();
            }
            _ => panic!("{mech}"),
        }
    }
    #[cfg(not(windows))]
    {
        let _ = mech;
        Command::new(&exe).args(args.split(' ')).spawn().unwrap();
    }
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    match a[0].as_str() {
        "run" => {
            for (first, second) in [("direct", "none"), ("direct", "direct"), ("direct", "startb"), ("direct", "startw"), ("direct", "ps"), ("startb", "none"), ("startw", "none")] {
                for how in ["plain", "clone", "clone-reading"] {
                    let port_file = std::env::temp_dir().join(format!("probe-{first}-{second}-{how}"));
                    let _ = std::fs::remove_file(&port_file);
                    let exe = std::env::current_exe().unwrap();
                    let mut server = Command::new(&exe)
                        .args(["server", first, second, port_file.to_str().unwrap(), how])
                        .spawn()
                        .unwrap();
                    let port: u16 = loop {
                        std::thread::sleep(Duration::from_millis(50));
                        if let Ok(p) = std::fs::read_to_string(&port_file).unwrap_or_default().trim().parse() {
                            break p;
                        }
                    };
                    let mut c = TcpStream::connect(("127.0.0.1", port)).unwrap();
                    server.wait().unwrap();
                    std::thread::sleep(Duration::from_secs(6));
                    c.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
                    let mut b = [0u8; 8];
                    let held = matches!(c.read(&mut b), Err(e) if matches!(e.kind(), std::io::ErrorKind::TimedOut | std::io::ErrorKind::WouldBlock));
                    println!("how={how:14} first={first:7} second={second:7} connection {}", if held { "HELD" } else { "closed" });
                    std::io::stdout().flush().unwrap();
                    std::thread::sleep(Duration::from_secs(14));
                }
            }
        }
        "server" => {
            let l = TcpListener::bind("127.0.0.1:0").unwrap();
            std::fs::write(&a[3], l.local_addr().unwrap().port().to_string()).unwrap();
            let how = a[4].clone();
            let (c, _) = l.accept().unwrap();
            // As tiny_http does: a second handle on the connection, and a thread waiting on it.
            let _clone = (how != "plain").then(|| c.try_clone().unwrap());
            if how == "clone-reading" {
                let mut r = c.try_clone().unwrap();
                std::thread::spawn(move || r.read(&mut [0u8; 8]));
                std::thread::sleep(Duration::from_millis(200));
            }
            launch(&a[1], &format!("child {}", a[2]));
            std::thread::sleep(Duration::from_millis(400));
            std::process::exit(0);
        }
        "child" => {
            if a[1] == "none" {
                std::thread::sleep(Duration::from_secs(18));
            } else {
                launch(&a[1], "sleep");
            }
        }
        "sleep" => std::thread::sleep(Duration::from_secs(12)),
        _ => {}
    }
}
