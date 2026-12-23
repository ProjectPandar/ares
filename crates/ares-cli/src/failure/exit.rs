use super::FamilyFailure;

impl FamilyFailure {
    pub(super) fn flush_and_exit_without_result(self) -> ! {
        #[cfg(target_os = "linux")]
        println!("run found error, return {}, exit...", self.return_code);
        #[cfg(not(target_os = "linux"))]
        println!("run found error, exit");
        eprint!("{}", self.stderr);
        std::process::exit(self.return_code);
    }

}
