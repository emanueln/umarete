use std::fs;
use std::process::Command;

#[test]
fn the_banking_switch_controls_the_report_and_csv() {
    let scratch = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"));
    fs::create_dir_all(scratch).unwrap();
    let csv = scratch.join(format!("banking-{}.csv", std::process::id()));

    for enabled in [false, true] {
        let mut sim = Command::new(env!("CARGO_BIN_EXE_umarete"));
        sim.args(["--grid", "6", "--across", "32", "--capacity", "75", "--tribes", "2", "--farming-tribes", "2",
            "--years", "1", "--seed", "19", "--no-progress", "--csv"]).arg(&csv);
        if !enabled {
            sim.arg("--no-banking");
        }
        let output = sim.output().unwrap();
        let data = fs::read_to_string(&csv).unwrap_or_default();
        if csv.exists() {
            fs::remove_file(&csv).unwrap();
        }

        assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
        let report = String::from_utf8(output.stdout).unwrap();
        assert_eq!(report.lines().any(|line| line.starts_with("Banking:")), enabled);
        let mut lines = data.lines();
        let head = lines.next().unwrap();
        assert_eq!(head.split(',').any(|column| column == "bills_redeemed"), enabled);
        assert_eq!(head.split(',').count(), lines.next().unwrap().split(',').count());
    }
}
