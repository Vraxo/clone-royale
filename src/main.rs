//! The program's entry point (`src/main.ts`): reads the command line and starts the game.

use std::path::PathBuf;
use std::process::ExitCode;

use clone_royale::game_main::{run, GameOptions, ScriptAction};
use clone_royale::host::page::Control;

const USAGE: &str = "\
Clone Royale

USAGE:
    clone-royale [OPTIONS]

OPTIONS:
    --dev                     Developer mode, like `?mode=dev` in the original: the battle's
                              history is kept, so the simulation tools can step back
    --size <WIDTH>x<HEIGHT>   Window size in pixels (default 1280x720)
    -h, --help                Show this text

Drawing a picture without opening a window:
    --screenshot <FILE.png>   Start a battle, do what the options below say in the order
                              given, write one picture of the page and exit
    --seed <NUMBER>           The battle's seed (default 1)
    --home                    Stay on the home screen instead of starting a battle
    --ticks <NUMBER>          Play this many simulation steps (30 per second)
    --tap <X>,<Y>             Press and release the pointer at this point of the page
    --press <ID>              Press and release the pointer in the middle of a control, named
                              by its element id in the original (menu-play, menu-settings,
                              menu-replays, game-menu-toggle, close-game-menu,
                              return-main-menu, new-battle, pause, play-again, watch-replay,
                              replay-play, replay-speed, replay-exit, replays-back,
                              replays-done, replays-refresh, ...) or simulation-tools,
                              local-replay-0, local-replay-1, ... The program stops with an
                              error if the control is not on the page or is covered
    --key <NAME>              Press a key, for example Escape
    --wait <FRAMES>           Let this many frames pass
    --scroll <X>,<Y>,<DOWN>   Turn the wheel by DOWN pixels with the pointer at this point
    --hold-preparation        A battle started after this stays in its first state, under the
                              overlay that says it is being prepared
";

fn parse(arguments: &[String]) -> Result<Option<GameOptions>, String> {
    let mut options = GameOptions::default();
    let mut index = 0;
    let value = |index: &mut usize, name: &str| -> Result<String, String> {
        *index += 1;
        arguments
            .get(*index)
            .cloned()
            .ok_or_else(|| format!("{name} needs a value"))
    };
    while index < arguments.len() {
        match arguments[index].as_str() {
            "-h" | "--help" => return Ok(None),
            "--dev" => options.developer_mode = true,
            "--screenshot" => {
                options.screenshot = Some(PathBuf::from(value(&mut index, "--screenshot")?))
            }
            "--seed" => {
                let text = value(&mut index, "--seed")?;
                options.seed = Some(text.parse().map_err(|_| {
                    format!("--seed: `{text}` is not a whole number from 0 to 4294967295")
                })?);
            }
            "--home" => options.home = true,
            "--ticks" => {
                let text = value(&mut index, "--ticks")?;
                options
                    .script
                    .push(ScriptAction::Ticks(text.parse().map_err(|_| {
                        format!("--ticks: `{text}` is not a whole number")
                    })?));
            }
            "--wait" => {
                let text = value(&mut index, "--wait")?;
                options
                    .script
                    .push(ScriptAction::Wait(text.parse().map_err(|_| {
                        format!("--wait: `{text}` is not a whole number")
                    })?));
            }
            "--key" => options
                .script
                .push(ScriptAction::Key(value(&mut index, "--key")?)),
            "--hold-preparation" => options.script.push(ScriptAction::HoldPreparation),
            "--tap" => {
                let text = value(&mut index, "--tap")?;
                let point = text
                    .split_once(',')
                    .and_then(|(x, y)| Some((x.parse::<f32>().ok()?, y.parse::<f32>().ok()?)));
                match point {
                    Some((x, y)) => options.script.push(ScriptAction::Tap(x, y)),
                    None => return Err(format!("--tap: `{text}` is not a point like 270,480")),
                }
            }
            "--press" => {
                let text = value(&mut index, "--press")?;
                match Control::from_element_id(&text) {
                    Some(control) => options.script.push(ScriptAction::Press(control, text)),
                    None => return Err(format!("--press: there is no control `{text}`")),
                }
            }
            "--scroll" => {
                let text = value(&mut index, "--scroll")?;
                let numbers: Vec<f32> = text
                    .split(',')
                    .filter_map(|number| number.parse().ok())
                    .collect();
                match numbers[..] {
                    [x, y, down] if text.split(',').count() == 3 => {
                        options.script.push(ScriptAction::Scroll(x, y, down));
                    }
                    _ => {
                        return Err(format!(
                            "--scroll: `{text}` is not a point and a distance like 640,360,200"
                        ))
                    }
                }
            }
            "--size" => {
                let text = value(&mut index, "--size")?;
                let size = text.split_once('x').and_then(|(width, height)| {
                    Some((width.parse::<u32>().ok()?, height.parse::<u32>().ok()?))
                });
                match size {
                    Some((width, height)) if width > 0 && height > 0 => {
                        options.size = Some((width, height))
                    }
                    _ => return Err(format!("--size: `{text}` is not a size like 1280x720")),
                }
            }
            other => return Err(format!("unknown option `{other}`")),
        }
        index += 1;
    }
    Ok(Some(options))
}

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    match parse(&arguments) {
        Ok(Some(options)) => {
            if run(options).is_success() {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            }
        }
        Ok(None) => {
            print!("{USAGE}");
            ExitCode::SUCCESS
        }
        Err(message) => {
            eprintln!("clone-royale: {message}\n\n{USAGE}");
            ExitCode::from(2)
        }
    }
}
