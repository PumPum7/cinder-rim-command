//! A Finder launch has no useful working directory. Never write into a signed bundle.
use std::{
    env, fs,
    io::{self, Write},
    path::{Path, PathBuf},
    sync::LazyLock,
};

fn bundle_contents(exe: &Path) -> Option<&Path> {
    let bin = exe.parent()?;
    let contents = bin.parent()?;
    (bin.ends_with("MacOS") && contents.ends_with("Contents")).then_some(contents)
}

static CONTENTS: LazyLock<Option<PathBuf>> = LazyLock::new(|| {
    let exe = env::current_exe().expect("Cannot locate game executable");
    bundle_contents(&exe).map(Path::to_owned)
});

pub static ASSETS: LazyLock<PathBuf> = LazyLock::new(|| match CONTENTS.as_ref() {
    Some(root) => root.join("Resources/assets"),
    None => Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets"),
});

pub fn data_dir() -> io::Result<PathBuf> {
    if CONTENTS.is_none() {
        return Ok(PathBuf::new());
    }
    let home = env::home_dir()
        .filter(|p| p.is_absolute())
        .ok_or_else(|| io::Error::other("No home folder"))?;
    let bundle_id = include_str!("../bundle-id.txt").trim();
    Ok(home.join("Library/Application Support").join(bundle_id))
}

pub fn load(name: &str) -> io::Result<String> {
    fs::read_to_string(data_dir()?.join("saves").join(name))
}

pub fn save(name: &str, text: &str) -> io::Result<()> {
    let dir = data_dir()?.join("saves");
    fs::create_dir_all(&dir)?;
    let path = dir.join(name);
    let temp = path.with_extension(format!("{}.tmp", std::process::id()));
    let mut file = fs::File::create(&temp)?;
    file.write_all(text.as_bytes())?;
    file.sync_all()?;
    fs::rename(temp, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundle_moves_with_its_executable_but_cargo_keeps_local_paths() {
        let root = Path::new("/Volumes/Other Disk/Playtest.app/Contents");
        assert_eq!(bundle_contents(&root.join("MacOS/game")), Some(root));
        assert_eq!(
            bundle_contents(Path::new("/user/target/release/game")),
            None
        );
        assert_eq!(bundle_contents(Path::new("/dev/MacOS/game")), None);
    }
}
