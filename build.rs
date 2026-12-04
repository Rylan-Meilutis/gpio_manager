use std::fs::{self, File};
use std::io::Write;
use std::path::Path;
use std::process::Command;


fn main() {
    let repo_url = "https://github.com/raspberrypi/utils.git";
    let repo_dir = "utils";
    let assets_dir = "assets";

    // Clone the repository
    if !Path::new(repo_dir).exists() {
        println!("Cloning the utils repository...");
        run(Command::new("git").args(["clone", "--depth", "1", repo_url, repo_dir]), "clone the utils repository");
    }

    // Build only the pinctrl project. Configuring the whole utils repo would also require the
    // dependencies of every other tool in it (e.g. curses), which can change upstream at any time.
    println!("Building pinctrl...");
    let pinctrl_src = format!("{}/pinctrl", repo_dir);
    let pinctrl_build = format!("{}/pinctrl/build", repo_dir);
    // pinctrl is embedded in the wheel and run at runtime, so link it statically: it then runs on any
    // Linux system no matter which glibc version it was built against.
    run(
        Command::new("cmake").args(["-S", &pinctrl_src, "-B", &pinctrl_build, "-DCMAKE_EXE_LINKER_FLAGS=-static"]),
        "configure pinctrl",
    );
    run(Command::new("cmake").args(["--build", &pinctrl_build, "--target", "pinctrl"]), "build pinctrl");

    // Create the assets directory if it doesn't exist
    fs::create_dir_all(assets_dir).expect("Failed to create the assets directory");

    // Copy the compiled pinctrl binary to the assets directory
    println!("Copying pinctrl to the assets directory...");
    fs::copy(format!("{}/pinctrl", pinctrl_build), format!("{}/pinctrl", assets_dir))
        .expect("Failed to copy the pinctrl binary to the assets directory");
    println!("pinctrl is now available in the assets directory.");

    //remove the utils directory
    //fs::remove_dir_all(repo_dir).unwrap();

    let pyi_parts_dir = Path::new("pyi_stubs");
    let output_pyi = Path::new("gpio_manager.pyi");
    let mut combined = File::create(output_pyi).expect("Could not create output .pyi file");

    // Sort so the combined stub is deterministic, with the module docstring/enums (common.pyi) first
    let mut parts: Vec<_> = fs::read_dir(pyi_parts_dir)
        .expect("Failed to read pyi_parts directory")
        .map(|entry| entry.expect("Failed to read directory entry").path())
        .filter(|path| path.extension().and_then(|ext| ext.to_str()) == Some("pyi"))
        .collect();
    parts.sort_by_key(|path| (path.file_name() != Some(std::ffi::OsStr::new("common.pyi")), path.clone()));

    for path in parts {
        let contents = fs::read_to_string(path).expect("Failed to read .pyi part");
        writeln!(combined, "{}", contents).expect("Failed to write to combined .pyi");
    }
}


/// Runs a command and panics with a clear message if it can't be started or exits unsuccessfully.
fn run(command: &mut Command, action: &str) {
    let status = command.status().unwrap_or_else(|e| panic!("Failed to {}: could not run {:?}: {}", action, command, e));
    if !status.success() {
        panic!("Failed to {}: {:?} exited with {}", action, command, status);
    }
}
