//! Build tasks for Numerals. Run `cargo xtask help` for the list.
//!
//! Each task builds what it needs first: `installer` builds the plugin and the app, `app` builds
//! the app's bundle on macOS, and so on. Compiling is cached by Cargo as usual, and the macOS app
//! bundle is remade every time. The slower packaging steps (the installers, the docs' npm install)
//! are skipped when their outputs are newer than everything they are made from; pass
//! `--force` to redo them.

use anyhow::{Context, Result, bail};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::SystemTime;

const USAGE: &str = "\
Usage: cargo xtask <task> [options]

Tasks:
  plugin      Build the CLAP plugin            -> target/bundled/Numerals.clap
  app         Build the standalone app         -> target/standalone/<profile>/numerals
                                                  (macOS: target/standalone/Numerals.app)
  installer   Build the installers for this system, after the plugin and app -> target/dist
                macOS: .dmg with a .pkg; Windows: setup .exe (needs Inno Setup's iscc);
                Linux: .deb and .tar.gz, plus an AppImage if appimagetool is on PATH
                or APPIMAGETOOL names it
  install     Build the plugin and app, then install them for you (--system: for everyone)
                macOS:   ~/Applications, ~/Library/Audio/Plug-Ins/CLAP
                         (--system: /Applications, /Library/Audio/Plug-Ins/CLAP)
                Windows: %LOCALAPPDATA%\\Programs\\Numerals, ...\\Programs\\Common\\CLAP
                         (--system: Program Files\\Numerals, Common Files\\CLAP)
                Linux:   ~/.local/bin, ~/.clap, ~/.local/share (menu entry and icons)
                         (--system: /usr/local/bin, /usr/lib/clap, /usr/local/share)
  uninstall   Remove what install put in place (add --system for a system install)
  all         plugin, app and installer
  check       cargo fmt --check, clippy (plugin and app) and every test
  docs        Build the documentation site (installs its npm packages when needed)
  icons       Redraw the app icons from packaging/icons (macOS only)
  clean-dist  Remove target/dist

  bundle, bundle-universal
              nice-plug's own bundler (cargo xtask bundle numerals --release)

Options:
  --debug      Build without optimisations (plugin and app; installers are always release)
  --universal  macOS: build for Apple silicon and Intel in one (needs both rustup targets)
  --force      Redo packaging steps even when their outputs are up to date
  --system     install, uninstall: for every user (may need sudo or an administrator)

Set XTASK_DEBUG=1 to see which input made a packaging step run again.
";

struct Opts {
    release: bool,
    universal: bool,
    force: bool,
    system: bool,
}

fn main() -> Result<()> {
    // `cargo run` gives this process the xtask package's own variables. Builds started from
    // here would pass them on, and some build scripts (ring's) rebuild when they change, so
    // builds from here and plain `cargo build` would keep invalidating each other.
    for (k, _) in std::env::vars_os() {
        let k = k.to_string_lossy().into_owned();
        if k == "CARGO_MANIFEST_DIR"
            || k == "CARGO_MANIFEST_PATH"
            || k == "CARGO_PRIMARY_PACKAGE"
            || k == "CARGO_CRATE_NAME"
            || k == "CARGO_BIN_NAME"
            || k.starts_with("CARGO_PKG_")
        {
            // SAFETY: nothing else runs yet; the process is still single-threaded.
            unsafe { std::env::remove_var(&k) };
        }
    }
    let mut args = std::env::args().skip(1);
    let Some(task) = args.next() else {
        print!("{USAGE}");
        return Ok(());
    };
    if task == "bundle" || task == "bundle-universal" {
        return nice_plug_xtask::main_with_args("cargo xtask", std::iter::once(task).chain(args));
    }
    let rest: Vec<String> = args.collect();
    let mut opts = Opts {
        release: true,
        universal: false,
        force: false,
        system: false,
    };
    for a in &rest {
        match a.as_str() {
            "--debug" => opts.release = false,
            "--universal" => opts.universal = true,
            "--force" => opts.force = true,
            "--system" => opts.system = true,
            other => bail!("unknown option {other}\n\n{USAGE}"),
        }
    }
    nice_plug_xtask::chdir_workspace_root()?;
    match task.as_str() {
        "plugin" => plugin(&opts),
        "app" => app(&opts).map(|_| ()),
        "installer" => installer(&opts),
        "all" => installer(&opts),
        "install" => install(&opts),
        "uninstall" => uninstall(&opts),
        "check" => check(),
        "docs" => docs(&opts),
        "icons" => icons(),
        "clean-dist" => {
            let _ = std::fs::remove_dir_all(target().join("dist"));
            Ok(())
        }
        "help" | "-h" | "--help" => {
            print!("{USAGE}");
            Ok(())
        }
        other => bail!("unknown task {other}\n\n{USAGE}"),
    }
}

/// Where the app is built. The plugin and the app build the `numerals` crate with different
/// features, and Cargo keeps one build of it per folder, so sharing one would rebuild it on
/// every switch. (It also keeps nice-plug's bundler, which bundles any `numerals` binary it
/// finds beside the plugin, from overwriting the app's bundle.)
fn app_target() -> PathBuf {
    target().join("standalone")
}

/// Cargo's target folder: `CARGO_TARGET_DIR`, or `target`.
fn target() -> PathBuf {
    std::env::var_os("CARGO_TARGET_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| "target".into())
}

fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

/// Run a command, failing if it fails.
fn run(cmd: &mut Command) -> Result<()> {
    eprintln!("> {cmd:?}");
    let status = cmd
        .status()
        .with_context(|| format!("could not run {:?}", cmd.get_program()))?;
    if !status.success() {
        bail!("{:?} failed ({status})", cmd.get_program());
    }
    Ok(())
}

fn cargo() -> Command {
    Command::new(std::env::var("CARGO").unwrap_or_else(|_| "cargo".into()))
}

fn mtime(p: &Path) -> Option<SystemTime> {
    std::fs::metadata(p).and_then(|m| m.modified()).ok()
}

/// The newest modification time in `p`, looking inside folders.
fn newest(p: &Path) -> Option<SystemTime> {
    let own = mtime(p)?;
    if !p.is_dir() {
        return Some(own);
    }
    let mut best = own;
    for e in std::fs::read_dir(p).ok()?.flatten() {
        if let Some(t) = newest(&e.path()) {
            best = best.max(t);
        }
    }
    Some(best)
}

/// Whether every output exists and is newer than every input: then a step can be skipped.
fn up_to_date(outputs: &[PathBuf], inputs: &[PathBuf], force: bool) -> bool {
    if force {
        return false;
    }
    let Some(oldest_out) = outputs.iter().map(|p| mtime(p)).collect::<Option<Vec<_>>>() else {
        return false;
    };
    let Some(oldest_out) = oldest_out.into_iter().min() else {
        return false;
    };
    inputs.iter().all(|p| {
        // A missing input is never up to date: let the step run and say what is missing.
        let ok = newest(p).is_some_and(|t| t <= oldest_out);
        if !ok && std::env::var_os("XTASK_DEBUG").is_some() {
            eprintln!("  newer than the output: {}", p.display());
        }
        ok
    })
}

fn skip(what: &str) {
    eprintln!("  {what} is up to date (--force to rebuild)");
}

/// The CLAP plugin, in target/bundled.
fn plugin(o: &Opts) -> Result<()> {
    let task = if o.universal && cfg!(target_os = "macos") {
        "bundle-universal"
    } else {
        "bundle"
    };
    let mut args = vec![task.to_string(), "numerals".into()];
    if o.release {
        args.push("--release".into());
    }
    nice_plug_xtask::main_with_args("cargo xtask", args)
}

/// The app's binary (and on macOS its bundle). Returns the binary's path.
fn app(o: &Opts) -> Result<PathBuf> {
    let profile = if o.release { "release" } else { "debug" };
    let bin = if o.universal && cfg!(target_os = "macos") {
        let targets = ["x86_64-apple-darwin", "aarch64-apple-darwin"];
        for t in targets {
            let mut c = cargo();
            c.args(["build", "-p", "numerals-app", "--target", t])
                .arg("--target-dir")
                .arg(app_target());
            if o.release {
                c.arg("--release");
            }
            run(&mut c)?;
        }
        let parts: Vec<PathBuf> = targets
            .iter()
            .map(|t| app_target().join(format!("{t}/{profile}/numerals")))
            .collect();
        let out = target().join(format!("numerals-universal-{profile}"));
        if !up_to_date(std::slice::from_ref(&out), &parts, o.force) {
            run(Command::new("lipo")
                .arg("-create")
                .arg("-output")
                .arg(&out)
                .args(&parts))?;
        }
        out
    } else {
        let mut c = cargo();
        c.args(["build", "-p", "numerals-app", "--target-dir"])
            .arg(app_target());
        if o.release {
            c.arg("--release");
        }
        run(&mut c)?;
        app_target().join(format!(
            "{profile}/numerals{}",
            std::env::consts::EXE_SUFFIX
        ))
    };
    if cfg!(target_os = "macos") {
        // Always wrapped again: debug and release share the one bundle, so its age says nothing
        // about which binary is in it, and redoing it takes only a copy and a signature.
        run(Command::new(".github/scripts/macos-app.sh")
            .arg(&bin)
            .arg(app_target())
            .arg(version()))?;
        run(Command::new("codesign")
            .args(["--force", "--deep", "--sign", "-"])
            .arg(app_target().join("Numerals.app")))?;
    }
    Ok(bin)
}

/// The installers for this system, in target/dist.
fn installer(o: &Opts) -> Result<()> {
    // Installers ship release builds.
    let o = Opts {
        release: true,
        universal: o.universal,
        force: o.force,
        system: false,
    };
    plugin(&o)?;
    let bin = app(&o)?;
    let dist = target().join("dist");
    std::fs::create_dir_all(&dist)?;
    let clap = target().join("bundled/Numerals.clap");
    let app_bundle = app_target().join("Numerals.app");
    let v = version();
    let common = |extra: &[&str]| -> Vec<PathBuf> {
        // The plugin's library, not its bundle: nice-plug rewrites the bundle on every run.
        let lib = target().join("release").join(format!(
            "{}numerals{}",
            std::env::consts::DLL_PREFIX,
            std::env::consts::DLL_SUFFIX
        ));
        let mut v: Vec<PathBuf> =
            vec![bin.clone(), lib, "packaging/icons".into(), "LICENSE".into()];
        v.extend(extra.iter().map(PathBuf::from));
        v
    };

    if cfg!(target_os = "macos") {
        let arch = if o.universal {
            "universal"
        } else if cfg!(target_arch = "aarch64") {
            "arm64"
        } else {
            "x86_64"
        };
        let out = dist.join(format!("Numerals-{v}-macos-{arch}.dmg"));
        if up_to_date(
            std::slice::from_ref(&out),
            &[common(&["packaging/macos"]), vec![app_bundle.clone()]].concat(),
            o.force,
        ) {
            skip("the macOS installer");
        } else {
            run(Command::new("packaging/macos/build-installer.sh")
                .arg(&app_bundle)
                .arg(&clap)
                .arg(v)
                .arg(&dist))?;
            // The script names it for release builds, which are universal.
            let made = dist.join(format!("Numerals-{v}-macos-universal.dmg"));
            if made != out {
                std::fs::rename(&made, &out)?;
            }
        }
    } else if cfg!(target_os = "windows") {
        let out = dist.join(format!("Numerals-{v}-windows-x86_64-setup.exe"));
        if up_to_date(
            std::slice::from_ref(&out),
            &common(&["packaging/windows"]),
            o.force,
        ) {
            skip("the Windows installer");
        } else {
            let stage = dist.join("stage");
            let _ = std::fs::remove_dir_all(&stage);
            std::fs::create_dir_all(&stage)?;
            std::fs::copy(&bin, stage.join("numerals.exe"))?;
            std::fs::copy(&clap, stage.join("Numerals.clap"))?;
            if Path::new("LICENSE").exists() {
                std::fs::copy("LICENSE", stage.join("LICENSE"))?;
            }
            let iscc = std::env::var("ISCC").unwrap_or_else(|_| {
                let default = r"C:\Program Files (x86)\Inno Setup 6\ISCC.exe";
                if Path::new(default).exists() {
                    default.into()
                } else {
                    "iscc".into()
                }
            });
            let root = std::env::current_dir()?;
            run(Command::new(iscc)
                .arg("/Qp")
                .arg(format!("/DAppVersion={v}"))
                .arg(format!("/DStage={}", root.join(&stage).display()))
                .arg(format!("/DOutDir={}", root.join(&dist).display()))
                .arg(r"packaging\windows\numerals.iss"))
            .context("Inno Setup 6 is needed: https://jrsoftware.org/isinfo.php (or set ISCC)")?;
        }
    } else {
        let linux = common(&["packaging/linux"]);
        let deb = dist.join(format!("numerals_{v}_amd64.deb"));
        if up_to_date(std::slice::from_ref(&deb), &linux, o.force) {
            skip("the .deb");
        } else {
            run(Command::new("packaging/linux/build-deb.sh")
                .arg(&bin)
                .arg(&clap)
                .arg(v)
                .arg(&dist))?;
        }
        let tgz = dist.join(format!("Numerals-{v}-linux-x86_64.tar.gz"));
        if up_to_date(std::slice::from_ref(&tgz), &linux, o.force) {
            skip("the .tar.gz");
        } else {
            run(Command::new("packaging/linux/build-tarball.sh")
                .arg(&bin)
                .arg(&clap)
                .arg(v)
                .arg(&dist))?;
        }
        let tool = std::env::var("APPIMAGETOOL").ok().or_else(|| {
            Command::new("appimagetool")
                .arg("--version")
                .output()
                .ok()
                .map(|_| "appimagetool".to_string())
        });
        let image = dist.join(format!("Numerals-{v}-x86_64.AppImage"));
        match tool {
            Some(_) if up_to_date(std::slice::from_ref(&image), &linux, o.force) => {
                skip("the AppImage")
            }
            Some(tool) => run(Command::new("packaging/linux/build-appimage.sh")
                .arg(&bin)
                .arg(v)
                .arg(&dist)
                .arg(tool))?,
            None => eprintln!("  No appimagetool: skipping the AppImage (set APPIMAGETOOL)"),
        }
    }
    eprintln!("Installers are in {}", dist.display());
    Ok(())
}

/// What CI's lint and test jobs run.
fn check() -> Result<()> {
    run(cargo().args(["fmt", "--all", "--", "--check"]))?;
    run(cargo().args([
        "clippy",
        "--workspace",
        "--all-targets",
        "--features",
        "numerals/assert_process_allocs",
        "--",
        "-D",
        "warnings",
    ]))?;
    run(cargo().args([
        "clippy",
        "-p",
        "numerals-app",
        "--all-targets",
        "--",
        "-D",
        "warnings",
    ]))?;
    run(cargo().args(["test", "--workspace", "--locked"]))
}

fn npm() -> Command {
    Command::new(if cfg!(windows) { "npm.cmd" } else { "npm" })
}

/// The documentation site, in docs/build.
fn docs(o: &Opts) -> Result<()> {
    let stamp = PathBuf::from("docs/node_modules/.package-lock.json");
    if up_to_date(
        std::slice::from_ref(&stamp),
        &["docs/package-lock.json".into()],
        o.force,
    ) {
        skip("docs/node_modules");
    } else {
        run(npm().arg("ci").current_dir("docs"))?;
    }
    run(npm().args(["run", "build"]).current_dir("docs"))
}

fn icons() -> Result<()> {
    if !cfg!(target_os = "macos") {
        bail!("the icons are drawn with CoreGraphics and need macOS");
    }
    run(&mut Command::new("packaging/icons/make-icons.sh"))
}

/// Where `install` puts things.
struct Places {
    /// The app: Numerals.app on macOS, the folder holding numerals.exe on Windows, the bin
    /// folder on Linux.
    app: PathBuf,
    clap: PathBuf,
    /// Linux: the share folder for the menu entry, AppStream data and icons.
    share: Option<PathBuf>,
}

fn env_path(var: &str) -> Result<PathBuf> {
    std::env::var_os(var)
        .map(PathBuf::from)
        .with_context(|| format!("{var} is not set"))
}

fn places(system: bool) -> Result<Places> {
    if cfg!(target_os = "macos") {
        let (apps, clap) = if system {
            (
                PathBuf::from("/Applications"),
                PathBuf::from("/Library/Audio/Plug-Ins/CLAP"),
            )
        } else {
            let home = env_path("HOME")?;
            (
                home.join("Applications"),
                home.join("Library/Audio/Plug-Ins/CLAP"),
            )
        };
        Ok(Places {
            app: apps.join("Numerals.app"),
            clap,
            share: None,
        })
    } else if cfg!(windows) {
        if system {
            Ok(Places {
                app: env_path("ProgramFiles")?.join("Numerals"),
                clap: env_path("CommonProgramFiles")?.join("CLAP"),
                share: None,
            })
        } else {
            let programs = env_path("LOCALAPPDATA")?.join("Programs");
            Ok(Places {
                app: programs.join("Numerals"),
                clap: programs.join("Common").join("CLAP"),
                share: None,
            })
        }
    } else if system {
        Ok(Places {
            app: "/usr/local/bin".into(),
            clap: "/usr/lib/clap".into(),
            share: Some("/usr/local/share".into()),
        })
    } else {
        let home = env_path("HOME")?;
        let share = std::env::var_os("XDG_DATA_HOME")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join(".local/share"));
        Ok(Places {
            app: home.join(".local/bin"),
            clap: home.join(".clap"),
            share: Some(share),
        })
    }
}

/// Copy a file or a folder (recursively), replacing what is there.
fn copy_all(from: &Path, to: &Path) -> Result<()> {
    if to.is_dir() {
        std::fs::remove_dir_all(to)
            .with_context(|| format!("could not replace {}", to.display()))?;
    }
    if from.is_dir() {
        std::fs::create_dir_all(to)?;
        for e in std::fs::read_dir(from)?.flatten() {
            copy_all(&e.path(), &to.join(e.file_name()))?;
        }
    } else {
        if let Some(parent) = to.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::copy(from, to).with_context(|| format!("could not copy to {}", to.display()))?;
    }
    Ok(())
}

const LINUX_ID: &str = "io.github.nikkomiu.numerals";
const ICON_SIZES: [u32; 8] = [16, 24, 32, 48, 64, 128, 256, 512];

/// Build the plugin and the app, then copy them into place.
fn install(o: &Opts) -> Result<()> {
    plugin(o)?;
    let bin = app(o)?;
    let at = places(o.system)?;
    let clap = at.clap.join("Numerals.clap");
    copy_all(&target().join("bundled/Numerals.clap"), &clap)?;
    if cfg!(target_os = "macos") {
        copy_all(&app_target().join("Numerals.app"), &at.app)?;
    } else if cfg!(windows) {
        copy_all(&bin, &at.app.join("numerals.exe"))?;
    } else {
        let dest = at.app.join("numerals");
        copy_all(&bin, &dest)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&dest, std::fs::Permissions::from_mode(0o755))?;
        }
        if let Some(share) = &at.share {
            let id = LINUX_ID;
            copy_all(
                Path::new(&format!("packaging/linux/{id}.desktop")),
                &share.join(format!("applications/{id}.desktop")),
            )?;
            copy_all(
                Path::new(&format!("packaging/linux/{id}.metainfo.xml")),
                &share.join(format!("metainfo/{id}.metainfo.xml")),
            )?;
            for s in ICON_SIZES {
                copy_all(
                    Path::new(&format!("packaging/icons/png/numerals-{s}.png")),
                    &share.join(format!("icons/hicolor/{s}x{s}/apps/{id}.png")),
                )?;
            }
            // Refresh menus and icons where the tools exist; nothing breaks without them.
            let _ = Command::new("update-desktop-database")
                .arg(share.join("applications"))
                .status();
            let _ = Command::new("gtk-update-icon-cache")
                .args(["-q", "-t"])
                .arg(share.join("icons/hicolor"))
                .status();
        }
    }
    eprintln!("Installed the app in {}", at.app.display());
    eprintln!("Installed the plugin as {}", clap.display());
    eprintln!("Rescan plugins in your DAW to pick it up.");
    Ok(())
}

/// Remove what `install` put in place.
fn uninstall(o: &Opts) -> Result<()> {
    let at = places(o.system)?;
    let mut gone: Vec<PathBuf> = vec![at.clap.join("Numerals.clap")];
    if cfg!(target_os = "macos") {
        gone.push(at.app.clone());
    } else if cfg!(windows) {
        gone.push(at.app.join("numerals.exe"));
    } else {
        gone.push(at.app.join("numerals"));
        if let Some(share) = &at.share {
            let id = LINUX_ID;
            gone.push(share.join(format!("applications/{id}.desktop")));
            gone.push(share.join(format!("metainfo/{id}.metainfo.xml")));
            for s in ICON_SIZES {
                gone.push(share.join(format!("icons/hicolor/{s}x{s}/apps/{id}.png")));
            }
        }
    }
    for p in gone {
        let r = if p.is_dir() {
            std::fs::remove_dir_all(&p)
        } else {
            std::fs::remove_file(&p)
        };
        match r {
            Ok(()) => eprintln!("Removed {}", p.display()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => bail!("could not remove {}: {e}", p.display()),
        }
    }
    if cfg!(windows) {
        let _ = std::fs::remove_dir(&at.app);
    }
    Ok(())
}
