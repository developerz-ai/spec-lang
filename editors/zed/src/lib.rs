//! What Zed asks of an extension that code has to answer: how the language server is started.

use zed_extension_api as zed;

struct SpecLang;

const PROGRAM: &str = "spec-lang";

impl zed::Extension for SpecLang {
    fn new() -> Self {
        SpecLang
    }

    fn language_server_command(
        &mut self,
        _: &zed::LanguageServerId,
        worktree: &zed::Worktree,
    ) -> zed::Result<zed::Command> {
        let command = worktree.which(PROGRAM).ok_or(
            "`spec-lang` is not on the PATH: `cargo install --locked --path src/crates/cli` in a checkout puts it there",
        )?;
        Ok(zed::Command { command, args: vec!["lsp".into()], env: worktree.shell_env() })
    }
}

zed::register_extension!(SpecLang);
