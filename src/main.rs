mod app;
mod buffer;
mod cli;
mod markdown;
mod search;
mod ui;

use std::io::{self, IsTerminal};
use std::time::Duration;

use clap::Parser;
use crossterm::{
    event::{self, Event},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use ratatui::{backend::CrosstermBackend, Terminal};

use app::App;
use buffer::{load_file, load_stdin, squeeze};
use cli::{extract_positional_args, Cli};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // 1. Collect args, prepend MORE env var if set
    let mut raw_args: Vec<String> = std::env::args().collect();
    if let Ok(more_env) = std::env::var("MORE") {
        let env_args: Vec<String> = more_env.split_whitespace().map(|s| s.to_string()).collect();
        if raw_args.len() > 1 {
            // Insert env args after program name
            let tail = raw_args.split_off(1);
            raw_args.extend(env_args);
            raw_args.extend(tail);
        } else {
            raw_args.extend(env_args);
        }
    }

    // 2. Extract +/pattern and +linenum before clap sees them
    let (cleaned_args, start_pattern, start_line) = extract_positional_args(raw_args);

    // 3. Parse CLI
    let mut config = Cli::parse_from(cleaned_args);
    config.start_pattern = start_pattern;
    config.start_line = start_line;

    // 4. Load buffers — if no files and stdin is a TTY, show help and exit
    if config.files.is_empty() && io::stdin().is_terminal() {
        use clap::CommandFactory;
        Cli::command().print_help()?;
        println!();
        std::process::exit(0);
    }

    let mut buffers = if config.files.is_empty() {
        vec![load_stdin()?]
    } else {
        let mut bufs = Vec::new();
        for path in &config.files {
            match load_file(path) {
                Ok(buf) => bufs.push(buf),
                Err(e) => {
                    eprintln!("morex: {}: {}", path.display(), e);
                }
            }
        }
        if bufs.is_empty() {
            eprintln!("morex: no readable files");
            std::process::exit(1);
        }
        bufs
    };

    // 5. Apply squeeze-blank
    if config.squeeze_blank {
        for buf in &mut buffers {
            buf.lines = squeeze(std::mem::take(&mut buf.lines));
        }
    }

    // 6. Detect markdown based on first file extension + flags
    let is_markdown = if config.no_markdown {
        false
    } else if config.markdown {
        true
    } else {
        config.files.first().is_some_and(|p| {
            matches!(
                p.extension().and_then(|e| e.to_str()),
                Some("md") | Some("markdown")
            )
        })
    };

    // 7. Create App
    let mut app = App::new(buffers, &config);
    app.is_markdown = is_markdown;

    // T-82: mark pipe input so backward scroll can be blocked
    app.is_pipe = config.files.is_empty();

    // T-83: POSIXLY_CORRECT disables exit-at-EOF extension
    if std::env::var("POSIXLY_CORRECT").is_ok() {
        app.exit_on_eof = false;
    }

    // T-84: MORESECURE / PAGERSECURE enable secure mode
    let secure_mode = std::env::var("MORESECURE").is_ok() || std::env::var("PAGERSECURE").is_ok();
    app.secure_mode = secure_mode;

    // 8. Apply start position
    if let Some(line) = config.start_line {
        app.jump_to_line(line.saturating_sub(1));
    }

    // 9. Set up terminal
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    // T-89: -p/print_over skips alternate screen
    if !config.print_over {
        execute!(stdout, EnterAlternateScreen)?;
    }
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    // Install a panic hook that restores the terminal before printing the panic
    let original_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |panic_info| {
        let _ = disable_raw_mode();
        let _ = execute!(io::stdout(), LeaveAlternateScreen);
        original_hook(panic_info);
    }));

    // Initial draw to get real terminal size
    app.ensure_markdown_rendered();
    terminal.draw(|f| {
        let size = f.area();
        app.viewport_height = (size.height as usize).saturating_sub(1).max(1);
        app.viewport_width = size.width as usize;
        ui::draw(f, &app);
    })?;

    // Apply start_pattern after we know the viewport
    if let Some(ref pat) = config.start_pattern.clone() {
        app.search_input = pat.clone();
        app.commit_search();
    }

    // 10. Event loop
    loop {
        app.ensure_markdown_rendered();
        terminal.draw(|f| {
            // T-90: -c/clean_print clears the screen before each page draw
            if app.clean_print {
                f.render_widget(ratatui::widgets::Clear, f.area());
            }
            ui::draw(f, &app);
        })?;

        if event::poll(Duration::from_millis(50))? {
            match event::read()? {
                Event::Key(key) => {
                    app.handle_key(key);
                }
                Event::Resize(w, h) => {
                    app.viewport_width = w as usize;
                    app.viewport_height = (h as usize).saturating_sub(1).max(1);
                }
                _ => {}
            }
        }

        if app.quit {
            break;
        }

        // Auto-quit at EOF if configured
        if app.exit_on_eof && app.at_eof() {
            break;
        }

        // T-88: -f/no_pause: auto-advance to next file at EOF
        if app.no_pause && app.at_eof() && app.file_idx + 1 < app.buffers.len() {
            app.next_file(1);
        }
    }

    // 11. Restore terminal
    disable_raw_mode()?;
    // T-89: only leave alternate screen if we entered it
    if !config.print_over {
        execute!(terminal.backend_mut(), LeaveAlternateScreen)?;
    }
    terminal.show_cursor()?;

    Ok(())
}
