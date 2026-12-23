//! 슈웅 명령줄. 주소, 포트, 연결 코드는 출력하지 않는다.

use std::io::Write;
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use shuung::{Peer, Problem, Result, Shuung};

#[derive(Parser)]
#[command(name = "shuung", version, about = "휴대폰 ADB에 Tailscale로 연결합니다")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// 휴대폰을 등록합니다. 먼저 휴대폰에서 슈웅 앱을 열어 두세요
    Add {
        /// Tailscale에 표시되는 휴대폰 이름. 휴대폰이 여러 대일 때 고릅니다
        #[arg(long)]
        phone: Option<String>,
        /// 슈웅에서 쓸 이름. 없으면 Tailscale 이름을 씁니다
        #[arg(long)]
        name: Option<String>,
    },
    /// 등록한 기기를 보여 줍니다
    List,
    /// 기기 등록을 지웁니다
    Remove { name: String },
    /// 기기에 연결합니다
    Connect { name: String },
    /// 슈웅이 만든 연결을 끊습니다
    Disconnect { name: String },
    /// 연결할 수 있는 상태인지 점검합니다. 이름이 없으면 모두 점검합니다
    Status { name: Option<String> },
}

fn main() -> ExitCode {
    match run(Cli::parse().command) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(problem) => {
            eprintln!("{problem}");
            ExitCode::FAILURE
        }
    }
}

fn run(command: Command) -> Result<bool> {
    let shuung = Shuung::open()?;
    match command {
        Command::Add { phone, name } => add(&shuung, phone, name)?,
        Command::List => {
            for device in shuung.devices()? {
                println!("{} ({})", device.name, device.model);
            }
        }
        Command::Remove { name } => {
            shuung.remove(&shuung.device(&name)?)?;
            println!("{name}: 등록을 지웠습니다. 휴대폰의 슈웅 앱에서도 이 PC를 등록 해제해 주세요");
        }
        Command::Connect { name } => {
            let connection = shuung.connect(&shuung.device(&name)?)?;
            println!("{name}: 연결했습니다 ({})", connection.model);
        }
        Command::Disconnect { name } => {
            shuung.disconnect(&shuung.device(&name)?)?;
            println!("{name}: 연결을 끊었습니다");
        }
        Command::Status { name } => return status(&shuung, name),
    }
    Ok(true)
}

fn add(shuung: &Shuung, phone: Option<String>, name: Option<String>) -> Result<()> {
    let mut phones = shuung.find_phones()?;
    phones.retain(|peer| phone.as_ref().is_none_or(|wanted| *wanted == peer.name));
    let peer = match phones.as_slice() {
        [] => return Err(Problem::AppNotResponding),
        [only] => only,
        several => choose(several)?,
    };
    let name = name.unwrap_or_else(|| peer.name.to_owned());
    let device = shuung.register(peer, &name, |number| {
        println!("{}의 슈웅 화면에 나온 확인 번호가 {} {}이면 '허용'을 눌러 주세요", peer.name, &number[..3], &number[3..]);
    })?;
    println!("{}: 등록했습니다 ({})", device.name, device.model);
    Ok(())
}

fn choose(phones: &[Peer]) -> Result<&Peer> {
    for (index, peer) in phones.iter().enumerate() {
        println!("{}. {}", index + 1, peer.name);
    }
    print!("등록할 휴대폰 번호: ");
    let mut answer = String::new();
    let read = std::io::stdout().flush().and_then(|()| std::io::stdin().read_line(&mut answer));
    read.map_err(|error| Problem::Store(error.to_string()))?;
    let index = answer.trim().parse::<usize>().ok().and_then(|number| number.checked_sub(1));
    index.and_then(|index| phones.get(index)).ok_or_else(|| Problem::UnknownDevice(answer.trim().into()))
}

fn status(shuung: &Shuung, name: Option<String>) -> Result<bool> {
    let devices = match name {
        Some(name) => vec![shuung.device(&name)?],
        None => shuung.devices()?,
    };
    let mut all_ready = true;
    for device in devices {
        let name = &device.name;
        match shuung.check(&device) {
            Ok(_) if shuung.is_connected(&device)? => println!("{name}: 연결돼 있습니다"),
            Ok(_) => println!("{name}: 연결할 수 있습니다"),
            Err(problem) => {
                all_ready = false;
                println!("{name}: {problem}");
            }
        }
    }
    Ok(all_ready)
}
