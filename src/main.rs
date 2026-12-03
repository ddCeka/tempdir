use clap::{CommandFactory, Parser, Subcommand, ValueEnum};
use clap_complete::engine::{ArgValueCompleter, CompletionCandidate};
use clap_complete::env::Shells;
use clap_complete::CompleteEnv;
use color_eyre::eyre::{bail, Context, ContextCompat};
use color_eyre::Result;
use fs_extra::dir::CopyOptions;
use std::default::Default;
use std::ffi::OsStr;
use std::fs::read_link;
use std::path::{Path, PathBuf};
use std::process::{exit, Command};

mod dl;

const TEMPDIR_PREFIX: &str = "TEMPDIR";
const TEMPDIRS: &str = ".cache";

#[derive(ValueEnum, Clone, Copy, Debug)]
enum CompletionShell {
    Bash,
    Zsh,
}

fn complete_tempdir_names(current: &OsStr) -> Vec<CompletionCandidate> {
    let prefix = current.to_str().unwrap_or("");
    let tempdirs = std::env::var_os("TEMPDIRS")
        .map(PathBuf::from)
        .or_else(|| std::env::home_dir().map(|h| h.join(TEMPDIRS)));

    let Some(dir) = tempdirs else {
        return Vec::new();
    };

    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };

    entries
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            if !name.starts_with(prefix) {
                return None;
            }
            let kind = if entry.path().is_symlink() {
                "temporary"
            } else {
                "persistent"
            };
            Some(CompletionCandidate::new(name).help(Some(kind.into())))
        })
        .collect()
}

/// Usage:
///
/// Put the following in your bashrc or zshrc file.
///
/// `function t() { cd $(tempdir $@ | tail -n 1) }`
///
/// Then use the `t` command.
#[derive(Parser, Debug)]
#[command(author, version, about)]
struct Cli {
    /// Generate shell completion script for bash or zsh
    #[arg(long, value_enum)]
    completions: Option<CompletionShell>,

    /// Optional name to operate on
    #[arg(add = ArgValueCompleter::new(complete_tempdir_names))]
    name: Option<String>,

    /// The location to symlink the temporary directories to for easy access.
    ///
    /// This allows you to easily see the tempdirs in your file browser for example.
    /// By default this is `$HOME/.cache`.
    #[clap(long, env)]
    tempdirs: Option<PathBuf>,

    #[command(subcommand)]
    command: Option<CliCommand>,
}

#[derive(Subcommand, Debug)]
enum CliCommand {
    /// persist the current tempdir.
    /// including `t shell` sessions
    Persist {
        /// the name of the dir to persist (you can also use the top-level name argument or by being in a tempdir)
        #[arg(add = ArgValueCompleter::new(complete_tempdir_names))]
        name: Option<String>,
    },

    /// Create a temporary directory with the most recently downloaded file copied into it.
    Dl {
        /// The name of the new temporary directory. Defaults to the name of the download
        name: Option<String>,

        /// Delete the original in the downloads directory
        #[arg(long, short)]
        r#move: bool,
    },

    /// don't show up in the list of tempdirs
    Hidden,

    /// Start a shell in a tempdir,
    /// deleting the tempdir when you leave the shell.
    /// (unless you use `t persist`)
    Shell,

    /// rename the current or specified tempdir
    Rename {
        #[arg(add = ArgValueCompleter::new(complete_tempdir_names))]
        from: Option<String>,
        to: Option<String>,
    },

    /// delete all tempdirs
    #[clap(alias = "d")]
    Delete {
        /// delete all *non-persistent* directories. To delete persistent directories, manually clear the tempdir
        #[arg(long, short)]
        all: bool,

        /// the name of the dir to delete (you can also use the top-level name argument or by being in a tempdir)
        #[arg(add = ArgValueCompleter::new(complete_tempdir_names))]
        name: Option<String>,
    },

    /// Download a git repository into a temporary directory.
    Git {
        /// The git url
        url: String,
    },

    /// info about the current tempdirs
    #[clap(alias = "s")]
    #[clap(alias = "list")]
    #[clap(alias = "l")]
    #[clap(alias = "ls")]
    Status,
}

fn create_dir_symlink(src: &Path, dst: &Path) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(src, dst)
    }
    #[cfg(windows)]
    {
        std::os::windows::fs::symlink_dir(src, dst)
    }
}

fn remove_dir_symlink(path: &Path) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        std::fs::remove_file(path)
    }
    #[cfg(windows)]
    {
        std::fs::remove_dir(path)
    }
}

fn cleanup(tempdirs: &Path) -> Result<()> {
    for i in std::fs::read_dir(tempdirs).wrap_err(format!("read {tempdirs:?}"))? {
        let i = i.wrap_err("read direntry")?;

        if i.path().is_symlink() && !read_link(i.path()).wrap_err("read link")?.exists() {
            eprintln!("cleaning up stale symlink {:?}", i.path());
            remove_dir_symlink(&i.path()).wrap_err("remove symlink")?;
        }
    }

    Ok(())
}

fn main() -> Result<()> {
    CompleteEnv::with_factory(Cli::command).complete();
    color_eyre::install()?;

    let args: Cli = match Cli::try_parse() {
        Ok(i) => i,
        Err(e) => {
            eprintln!("{}", e.render());
            exit(e.exit_code());
        }
    };

    if let Some(shell) = args.completions {
        let shell_name = match shell {
            CompletionShell::Bash => "bash",
            CompletionShell::Zsh => "zsh",
        };
        let shells = Shells::builtins();
        let completer = shells.completer(shell_name).expect("valid shell");
        let mut buf = Vec::new();
        completer
            .write_registration("COMPLETE", "tempdir", "tempdir", "tempdir", &mut buf)
            .wrap_err("generate completion script")?;
        let script = String::from_utf8_lossy(&buf);
        print!("{script}");
        if matches!(shell, CompletionShell::Zsh) {
            println!("compdef _clap_dynamic_completer_tempdir t");
        } else {
            println!("complete -o nospace -o bashdefault -F _clap_dynamic_completer_tempdir t");
        }
        exit(0);
    }

    let home = std::env::home_dir().wrap_err("couldn't get home directory")?;
    let tempdirs = args.tempdirs.unwrap_or_else(|| home.join(TEMPDIRS));
    if !tempdirs.exists() {
        std::fs::create_dir_all(&tempdirs).wrap_err(format!("create tempdirs ({tempdirs:?})"))?;
    }

    // first see if there are any stale symlinks (for after boot)
    cleanup(&tempdirs)?;

    let name = args
        .name
        .clone()
        .map(Ok)
        .unwrap_or_else(|| new_name(&tempdirs))?;

    let cwd = std::env::current_dir().wrap_err("get current dir")?;
    let pwd = {
        let pwd = std::env::var("PWD").wrap_err("get pwd")?;
        if pwd.is_empty() {
            None
        } else {
            Some(PathBuf::from(pwd))
        }
    };

    let orig = pwd.clone().unwrap_or(cwd.clone());

    let go_to: Option<PathBuf> = match args.command {
        None => Some(create_tempdir(
            &tempdirs,
            &name,
            &cwd,
            pwd.as_deref(),
            true,
        )?),
        Some(CliCommand::Shell) => {
            shell(&tempdirs, &name, &cwd, &pwd)?;
            None
        }
        Some(CliCommand::Persist { name }) => {
            fn persist(p: &Path) -> Result<()> {
                if !p.is_symlink() {
                    eprintln!("{p:?} was already persistent");

                    return Ok(());
                }

                let original_target = read_link(p).wrap_err("read link")?;

                // unlink the original reference
                remove_dir_symlink(p).wrap_err("unlink")?;

                eprintln!("moving from {original_target:?} to {p:?}");
                // but then move the original temporary dir to where the symlink used to be
                fs_extra::dir::move_dir(
                    &original_target,
                    p,
                    &CopyOptions {
                        copy_inside: true,
                        ..Default::default()
                    },
                )
                .wrap_err("copy to original symlink location")?;

                eprintln!("{:?} is now persistent", p);
                Ok(())
            }

            if let Some(i) =
                in_tempdir(&tempdirs, &cwd, pwd.as_deref()).wrap_err("in tempdir while renaming")?
            {
                let original_symlink = i.as_path();
                persist(original_symlink)?;

                Some(i)
            } else if let Some(ref n) = args.name {
                let original_symlink = tempdirs.join(n);
                if !original_symlink.exists() {
                    eprintln!("{original_symlink:?} doesn't exist");
                    None
                } else {
                    persist(&original_symlink)?;

                    Some(tempdirs)
                }
            } else if let Some(ref n) = name {
                let original_symlink = tempdirs.join(n);
                if !original_symlink.exists() {
                    eprintln!("{original_symlink:?} doesn't exist");
                    None
                } else {
                    persist(&original_symlink)?;

                    Some(tempdirs)
                }
            } else {
                eprintln!("not in a tempdir and no tempdir specified (use --all if you want to delete them all)");
                None
            }
        }
        Some(CliCommand::Delete { all: true, name: _ }) => {
            delete_all(&tempdirs)?;
            None
        }
        Some(CliCommand::Delete { all: false, name }) => {
            if let Some(i) =
                in_tempdir(&tempdirs, &cwd, pwd.as_deref()).wrap_err("in tempdir while renaming")?
            {
                let original_symlink = i.as_path();
                delete(original_symlink)?;

                Some(tempdirs)
            } else if let Some(ref n) = args.name {
                let original_symlink = tempdirs.join(n);
                if !original_symlink.exists() {
                    eprintln!("{original_symlink:?} doesn't exist");
                    None
                } else {
                    remove_dir_symlink(&original_symlink)
                        .wrap_err(format!("remove symlink {:?}", original_symlink))?;
                    delete(&original_symlink)?;

                    Some(tempdirs)
                }
            } else if let Some(ref n) = name {
                let original_symlink = tempdirs.join(n);
                if !original_symlink.exists() {
                    eprintln!("{original_symlink:?} doesn't exist");
                    None
                } else {
                    delete(&original_symlink)?;

                    Some(tempdirs)
                }
            } else {
                eprintln!("not in a tempdir and no tempdir specified (use --all if you want to delete them all)");
                None
            }
        }
        Some(CliCommand::Hidden) => Some(create_tempdir(
            &tempdirs,
            &name,
            &cwd,
            pwd.as_deref(),
            false,
        )?),
        Some(CliCommand::Status) => {
            if let Some(i) = in_tempdir(&tempdirs, &cwd, pwd.as_deref())
                .wrap_err("in tempdir while getting status")?
            {
                if i.is_symlink() {
                    eprintln!("currently in tempdir {i:?}");
                    eprintln!(
                        "which is a symlink to {:?}",
                        std::fs::read_link(&i).wrap_err("read link")?
                    )
                } else {
                    eprintln!("currently in persisted tempdir {i:?}");
                }
            } else {
                eprintln!("currently not in a tempdir");
            }

            active_tempdirs(&tempdirs)?;
            None
        }
        Some(CliCommand::Rename { from, to }) => {
            if let Some(mut new_name) = from.clone() {
                if let Some(to) = to.clone() {
                    new_name = to;
                }

                if let Some(i) = in_tempdir(&tempdirs, &cwd, pwd.as_deref())
                    .wrap_err("in tempdir while renaming")?
                {
                    let original_symlink = i.as_path();
                    let new_symlink = tempdirs.join(new_name);

                    if rename(original_symlink, &new_symlink)? {
                        Some(new_symlink)
                    } else {
                        None
                    }
                } else if let Some(ref n) = args.name {
                    let original_symlink = tempdirs.join(n);
                    if !original_symlink.exists() {
                        eprintln!("{original_symlink:?} doesn't exist");
                    } else {
                        let new_symlink = tempdirs.join(new_name);

                        rename(&original_symlink, &new_symlink)?;
                    }
                    None
                } else if let Some(ref n) = from {
                    if to.is_some() {
                        let original_symlink = tempdirs.join(n);
                        if !original_symlink.exists() {
                            eprintln!("{original_symlink:?} doesn't exist");
                        } else {
                            let new_symlink = tempdirs.join(new_name);

                            rename(&original_symlink, &new_symlink)?;
                        }
                        None
                    } else {
                        eprintln!("not in a tempdir and no tempdir specified");
                        None
                    }
                } else {
                    eprintln!("not in a tempdir and no tempdir specified");
                    None
                }
            } else {
                eprintln!("you have to specify a new name");
                None
            }
        }
        Some(CliCommand::Dl { name, r#move }) => {
            let dl_dir = dl::find_downloads_dir(home)?;
            eprintln!("resolved download directory to {dl_dir:?}");

            let Some((_, most_recent_dl)) = dl::find_most_recent_download(dl_dir)? else {
                eprintln!("no downloads");
                exit(0);
            };

            eprintln!("most recently downloaded file: {:?}", most_recent_dl);

            let filename = most_recent_dl.file_stem().expect("download has filename");
            let name = name.unwrap_or_else(|| filename.to_string_lossy().to_string());
            let res = create_tempdir(&tempdirs, name.as_ref(), &cwd, pwd.as_deref(), true)?;

            if r#move {
                fs_extra::move_items(&[most_recent_dl], &res, &CopyOptions::default())
                    .wrap_err("move file to tempdir")?;
            } else {
                fs_extra::copy_items(&[most_recent_dl], &res, &CopyOptions::default())
                    .wrap_err("move file to tempdir")?;
            }

            Some(res)
        }
        Some(CliCommand::Git { url }) => {
            let parsed = gix_url::parse(url.as_str()).wrap_err("couldn't parse git url")?;
            let path_str = parsed.path.to_string();
            let last_segment = path_str
                .trim_end_matches('/')
                .rsplit('/')
                .next()
                .filter(|s| !s.is_empty())
                .wrap_err("git url missing repository name")?;
            let name = last_segment.strip_suffix(".git").unwrap_or(last_segment);

            if tempdirs.join(name).exists() {
                eprintln!("Tempdir {name} exists, going there");
                Some(tempdirs.join(name))
            } else {
                eprintln!("Cloning into tempdir: {name}");
                let res = create_tempdir(&tempdirs, name, &cwd, pwd.as_deref(), true)?;

                let mut cmd = Command::new("git")
                    .arg("clone")
                    .arg(url)
                    .arg(&res)
                    .spawn()
                    .wrap_err("spawn git process")?;
                let status = cmd.wait().wrap_err("run git")?;
                if !status.success() {
                    bail!("git command failed");
                }

                Some(res)
            }
        }
    };

    // the path printed here is where we will cd to after
    if let Some(i) = go_to {
        println!("\n\n{}", i.to_string_lossy());
    } else {
        println!("\n\n{}", orig.to_string_lossy());
    }
    exit(0)
}

fn shell(tempdirs: &Path, name: &str, cwd: &Path, pwd: &Option<PathBuf>) -> Result<()> {
    let res = create_tempdir(tempdirs, name, cwd, pwd.as_deref(), true)?;
    let mut shell = std::env::var("SHELL").wrap_err("shell envvar")?;
    if shell.is_empty() && Path::new("/bin/zsh").exists() {
        shell = "/bin/zsh".to_string();
    }

    if shell.is_empty() && Path::new("/bin/bash").exists() {
        shell = "/bin/bash".to_string();
    }

    let mut cmd = Command::new(shell);
    // this only sets the cd path which resolves symlinks
    cmd.current_dir(&res);
    // but most shells actually show what path you're in based on `pwd` and PWD
    // so we also set that
    cmd.env("PWD", &res);
    let mut child = cmd.spawn().wrap_err("spawn shell")?;
    child.wait().wrap_err("wait for child")?;

    if res.is_symlink() {
        // find the symlink target
        let target = std::fs::read_link(&res).wrap_err("read link")?;
        // unlink the link so only the /tmp/... remains
        remove_dir_symlink(&res).wrap_err("unlink")?;
        // remove the /tmp/... dir too
        std::fs::remove_dir_all(target).wrap_err("remove dir")?;
    }

    Ok(())
}

pub fn rename(old: &Path, new: &Path) -> Result<bool> {
    if new.exists() {
        eprintln!("can't rename to {new:?} because it already exists");
        return Ok(false);
    }

    if !old.is_symlink() {
        // if it's a folder, rename normally
        eprintln!("renaming persistent tempdir {old:?} to {new:?}");
        std::fs::rename(old, new).wrap_err("rename")?;
    } else {
        eprintln!("renaming tempdir {old:?} to {new:?}");
        // else unlink and create a new link
        let target = std::fs::read_link(old).wrap_err("read link")?;
        remove_dir_symlink(old).wrap_err("unlink old")?;
        create_dir_symlink(&target, new).wrap_err("symlink new")?;
    }
    Ok(true)
}

pub fn delete(path: &Path) -> Result<()> {
    if path.is_symlink() {
        eprintln!("deleting {:?}", path);
        remove_dir_symlink(path).wrap_err(format!("remove symlink {:?}", path))?;
    } else {
        eprintln!("deleting {:?} (persistent)", path);
        std::fs::remove_dir_all(path)?;
    }

    Ok(())
}

pub fn active_tempdirs(tempdirs: &Path) -> Result<()> {
    let mut first = true;
    for i in std::fs::read_dir(tempdirs).wrap_err(format!("read {tempdirs:?}"))? {
        let i = i.wrap_err("read direntry")?;
        if first {
            eprintln!("active tempdirs:");
            first = false;
        }

        if i.path().is_symlink() {
            eprintln!("{}", i.path().to_string_lossy());
        } else {
            eprintln!("{} (persistent)", i.path().to_string_lossy());
        }
    }

    if first {
        eprintln!("no active tempdirs");
    }

    Ok(())
}

pub fn in_tempdir(tempdirs: &Path, cwd: &Path, pwd: Option<&Path>) -> Result<Option<PathBuf>> {
    let tmp = std::env::temp_dir();

    fn find_parent(path: &Path, tmp: &Path, tempdirs: &Path) -> Result<Option<PathBuf>> {
        if let Some(i) = path.parent() {
            if i == tmp || i == tempdirs {
                Ok(Some(path.to_path_buf()))
            } else {
                find_parent(i, tmp, tempdirs)
            }
        } else {
            Ok(None)
        }
    }

    if let Some(pwd) = pwd {
        for part in &pwd.canonicalize().wrap_err("canonicalize pwd")? {
            if part.to_string_lossy().starts_with(TEMPDIR_PREFIX) {
                return find_parent(pwd, &tmp, tempdirs);
            }
        }

        if pwd.starts_with(tempdirs) {
            if let Some(first) = pwd
                .strip_prefix(tempdirs)
                .wrap_err("strip prefix")?
                .iter()
                .next()
            {
                return Ok(Some(tempdirs.join(first)));
            }
        }
    }

    for part in cwd {
        if part.to_string_lossy().starts_with(TEMPDIR_PREFIX) {
            return find_parent(cwd, &tmp, tempdirs);
        }
    }

    Ok(None)
}

pub fn new_name(path: &Path) -> Result<String> {
    let mut highest_unnamed = 0;
    for i in std::fs::read_dir(path).wrap_err(format!("read {path:?}"))? {
        let i = i.wrap_err("read direntry")?;
        if let Some(rest) = i.file_name().to_string_lossy().strip_prefix("tempdir_") {
            if let Ok(i) = rest.parse::<usize>() {
                highest_unnamed = highest_unnamed.max(i);
            }
        }
    }

    loop {
        let name = format!("tempdir_{}", highest_unnamed + 1);
        if path.join(&name).exists() {
            highest_unnamed += 1;
            continue;
        }

        return Ok(name);
    }
}

pub fn delete_all(tempdirs: &Path) -> Result<()> {
    for i in std::fs::read_dir(tempdirs).wrap_err(format!("read {tempdirs:?}"))? {
        let i = i.wrap_err("read direntry")?;
        if i.metadata().wrap_err("get direntry metadata")?.is_symlink() {
            remove_dir_symlink(&i.path()).wrap_err(format!("remove symlink {:?}", i.path()))?;
            eprintln!("deleting {:?}", i.path());
        }
    }

    Ok(())
}

pub fn create_tempdir(
    tempdirs: &Path,
    name: &str,
    cwd: &Path,
    pwd: Option<&Path>,
    symlink: bool,
) -> Result<PathBuf> {
    let symlink_path = tempdirs.join(name);

    if symlink_path.exists() {
        eprintln!(
            "{:?} already exists (specify a different name)",
            symlink_path
        );
        return Ok(pwd.unwrap_or(cwd).to_path_buf());
    }

    let dir = tempfile::Builder::new()
        .prefix(TEMPDIR_PREFIX)
        .tempdir()
        .wrap_err("create temp dir")?
        .keep();

    Ok(if symlink {
        eprintln!("cd into {symlink_path:?}");
        create_dir_symlink(&dir, &symlink_path).wrap_err("create symlink")?;

        symlink_path
    } else {
        eprintln!("cd into {dir:?}");

        dir
    })
}
