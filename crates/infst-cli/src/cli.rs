//! CLI argument definitions for infst.

use clap::{Parser, Subcommand};

/// Web service used when no endpoint is given or saved.
pub const DEFAULT_ENDPOINT: &str = "https://infst.dqn270.workers.dev";

#[derive(Parser)]
#[command(name = "infst")]
#[command(about = "INFINITAS score tracker", version)]
pub struct Args {
    /// Load offsets from file (skip automatic detection)
    #[arg(long, value_name = "FILE")]
    pub offsets_file: Option<String>,

    /// API endpoint URL
    #[arg(long, env = "INFST_API_ENDPOINT")]
    pub api_endpoint: Option<String>,

    /// API token
    #[arg(long, env = "INFST_API_TOKEN")]
    pub api_token: Option<String>,

    /// Enable git integration (auto commit & push scores on each play)
    #[arg(short, long)]
    pub git: bool,

    /// Git repository directory for score tracking (default: current directory)
    #[arg(short = 'r', long, value_name = "PATH", default_value = ".")]
    pub git_repo: String,

    #[command(subcommand)]
    pub command: Option<Command>,
}

#[derive(Subcommand)]
pub enum Command {
    /// Search for memory offsets interactively
    FindOffsets {
        /// Output file path
        #[arg(short, long, default_value = "offsets.txt")]
        output: String,
        /// Process ID (skip automatic detection)
        #[arg(long)]
        pid: Option<u32>,
    },
    /// Analyze memory structure (debug mode)
    Analyze {
        /// Address to analyze (hex, e.g., 0x14314A50C)
        #[arg(long)]
        address: Option<String>,
        /// Process ID (skip automatic detection)
        #[arg(long)]
        pid: Option<u32>,
    },
    /// Show game and offset status
    Status {
        /// Load offsets from file
        #[arg(long, value_name = "FILE")]
        offsets_file: Option<String>,
        /// Process ID (skip automatic detection)
        #[arg(long)]
        pid: Option<u32>,
        /// Output as JSON
        #[arg(long)]
        json: bool,
    },
    /// Dump memory structures
    Dump {
        /// Load offsets from file
        #[arg(long, value_name = "FILE")]
        offsets_file: Option<String>,
        /// Process ID (skip automatic detection)
        #[arg(long)]
        pid: Option<u32>,
        /// Output file path (JSON)
        #[arg(short, long)]
        output: Option<String>,
    },
    /// Scan for song database
    Scan {
        /// Load offsets from file
        #[arg(long, value_name = "FILE")]
        offsets_file: Option<String>,
        /// Process ID (skip automatic detection)
        #[arg(long)]
        pid: Option<u32>,
        /// Scan range in bytes (default: 1MB)
        #[arg(long, default_value = "1048576")]
        range: usize,
        /// TSV file for matching
        #[arg(long)]
        tsv: Option<String>,
        /// Output file path (JSON)
        #[arg(short, long)]
        output: Option<String>,
        /// Entry size in bytes (default: 1200)
        #[arg(long)]
        entry_size: Option<usize>,
    },
    /// Explore memory structure at a specific address
    Explore {
        /// Base address to explore (hex, e.g., 0x1431865A0)
        #[arg(long)]
        address: String,
        /// Process ID (skip automatic detection)
        #[arg(long)]
        pid: Option<u32>,
    },
    /// Dump raw bytes from memory (hexdump)
    Hexdump {
        /// Start address (hex, e.g., 0x1431B08A0)
        #[arg(long)]
        address: String,
        /// Number of bytes to dump (default: 256)
        #[arg(long, default_value = "256")]
        size: usize,
        /// Include ASCII representation
        #[arg(long)]
        ascii: bool,
        /// Process ID (skip automatic detection)
        #[arg(long)]
        pid: Option<u32>,
    },
    /// Search for values in memory
    Search {
        /// Search for a string (Shift-JIS encoded)
        #[arg(long)]
        string: Option<String>,
        /// Search for a 32-bit integer
        #[arg(long)]
        i32: Option<i32>,
        /// Search for a 16-bit integer
        #[arg(long)]
        i16: Option<i16>,
        /// Search for a byte pattern (hex, e.g., "00 04 07 0A", use ?? for wildcard)
        #[arg(long)]
        pattern: Option<String>,
        /// Maximum number of results (default: 10)
        #[arg(long, default_value = "10")]
        limit: usize,
        /// Process ID (skip automatic detection)
        #[arg(long)]
        pid: Option<u32>,
    },
    /// Calculate offset between two addresses
    Offset {
        /// Start address (hex)
        #[arg(long)]
        from: String,
        /// End address (hex)
        #[arg(long)]
        to: String,
    },
    /// Validate memory structures
    Validate {
        #[command(subcommand)]
        target: ValidateTarget,
    },
    /// Export all play data (scores, lamps, miss counts)
    Export {
        /// Output file path (defaults to stdout)
        #[arg(long, short)]
        output: Option<String>,
        /// Output format
        #[arg(long, short, value_enum, default_value = "tsv")]
        format: ExportFormat,
        /// Process ID (skip automatic detection)
        #[arg(long)]
        pid: Option<u32>,
    },
    /// Login to the infst web service
    Login {
        /// API endpoint URL
        #[arg(
            long,
            env = "INFST_API_ENDPOINT",
            default_value = DEFAULT_ENDPOINT
        )]
        endpoint: String,
    },
    /// Sync all play data to the web service
    Sync {
        /// API endpoint URL
        #[arg(long, env = "INFST_API_ENDPOINT")]
        endpoint: Option<String>,
        /// API token
        #[arg(long, env = "INFST_API_TOKEN")]
        token: Option<String>,
        /// Process ID (skip automatic detection)
        #[arg(long)]
        pid: Option<u32>,
    },
    /// Open the web interface in the default browser
    Web {
        /// API endpoint URL (defaults to saved credentials or the infst web service)
        #[arg(long, env = "INFST_API_ENDPOINT")]
        endpoint: Option<String>,
    },
    /// Upload tracker data to the web service
    Upload {
        /// Tracker TSV file path
        #[arg(long, short = 't', default_value = "tracker.tsv")]
        tracker: String,
        /// Title mapping JSON file path
        #[arg(long, short = 'm', default_value = "title-mapping.json")]
        mapping: String,
        /// API endpoint URL
        #[arg(long, env = "INFST_API_ENDPOINT")]
        endpoint: Option<String>,
        /// API token
        #[arg(long, env = "INFST_API_TOKEN")]
        token: Option<String>,
    },
    /// Probe a song entry structure in memory (debug tool for version changes)
    ProbeEntry {
        /// Song ID to search for (e.g., 1001)
        #[arg(long)]
        song_id: i32,
        /// Process ID (skip automatic detection)
        #[arg(long)]
        pid: Option<u32>,
    },
    /// Investigate song_id mapping between entry table and game
    SongidMap {
        /// Process ID (skip automatic detection)
        #[arg(long)]
        pid: Option<u32>,
    },
    /// Manage INFINITAS launcher (URL handler + Special K)
    Launch {
        #[command(subcommand)]
        action: LaunchAction,
    },
}

#[derive(Subcommand)]
pub enum LaunchAction {
    /// Install URL handler and Special K (requires admin)
    Install {
        /// Enable ASIO audio mode with spoofed Xonar device
        #[arg(long)]
        asio: bool,
        /// ASIO driver to spoof as Xonar (auto-selected if not specified)
        #[arg(long)]
        asio_device: Option<String>,
    },
    /// Uninstall: restore original launcher
    Uninstall,
    /// Handle a bm2dxinf:// URL (called by browser)
    Run {
        /// The bm2dxinf:// URL
        url: String,
        /// Enable ASIO audio mode
        #[arg(long)]
        asio: bool,
    },
}

#[derive(Clone, clap::ValueEnum)]
pub enum ExportFormat {
    Tsv,
    Json,
}

#[derive(Subcommand)]
pub enum ValidateTarget {
    /// Validate a song entry structure
    SongEntry {
        /// Address of the song entry (hex, e.g., 0x1431B08A0)
        #[arg(long)]
        address: String,
        /// Process ID (skip automatic detection)
        #[arg(long)]
        pid: Option<u32>,
    },
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A push to main deploys `web/wrangler.toml`, and a config that lists only
    /// custom domains turns the workers.dev address off.
    #[test]
    fn default_endpoint_is_where_the_worker_is_deployed() {
        let config: toml::Table = include_str!("../../../web/wrangler.toml").parse().unwrap();

        assert_eq!(
            config.get("workers_dev").and_then(|v| v.as_bool()),
            Some(true)
        );
        assert!(!config.contains_key("routes"));
        assert_eq!(config["vars"]["APP_URL"].as_str(), Some(DEFAULT_ENDPOINT));
        assert!(DEFAULT_ENDPOINT.ends_with(".workers.dev"));
    }
}
