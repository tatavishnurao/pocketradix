use kv_pool::trace::{Command, TracedCache};
fn main() -> Result<(), String> {
    let mut trace = TracedCache::new(4);
    for command in [
        Command::Allocate {
            request: 1,
            count: 2,
        },
        Command::Insert {
            request: 1,
            key: vec![1, 2],
            pages: vec![0, 1],
        },
        Command::Allocate {
            request: 2,
            count: 2,
        },
        Command::Insert {
            request: 2,
            key: vec![1, 3],
            pages: vec![2, 3],
        },
        Command::Match { key: vec![1, 2] },
        Command::Lock { node: 1 },
        Command::Evict { count: 4 },
        Command::Unlock { node: 1 },
        Command::Evict { count: 4 },
    ] {
        trace.execute(command)?;
    }
    let text = trace.json_lines()?;
    let replay = TracedCache::replay(&text)?;
    if replay.json_lines()? != text {
        return Err("trace differs".into());
    }
    print!("{text}");
    eprintln!(
        "replay verified; {} of {} pages free",
        replay.cache().available(),
        replay.cache().capacity()
    );
    Ok(())
}
