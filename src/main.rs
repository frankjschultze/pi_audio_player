use actix_web::{web, App, HttpResponse, HttpServer, Responder};
use actix_files::Files;
use std::process::Command;
use std::sync::Mutex;
use std::io::Error;

// --- Configuration ---

// Define the list of stream URLs and their IDs.
// IMPORTANT: Ensure these are your valid, working stream URLs.
const AUDIO_STREAMS: [&str; 5] = [
    "https://edge.iono.fm/xice/54_medium.aac", // Using the working AAC stream for ID 0
    "https://edge.iono.fm/xhls/51_medium.m3u8",
    "https://edge.iono.fm/xhls/82_medium.m3u8",
    "https://edge.iono.fm/xhls/ofm_live_medium.m3u8",
    "https://edge.iono.fm/xhls/212_medium.m3u8",
];

const LISTEN_PORT: u16 = 8080;

// Application State (simplified, as we now only need to manage the command state)
struct AppState {
    // Placeholder to satisfy web::Data requirement, Mutex<()>.
    _placeholder: Mutex<()>, 
}


// --- Utility Functions for FFplay Control ---

/// Stops any running ffplay or mpg123 process using 'killall'.
fn stop_playback_command() -> Result<(), Error> {
    // We try to kill both just in case, though ffplay is the focus.
    let _ = Command::new("killall")
        .arg("ffplay")
        .output();
    
    // We'll also kill mpg123, just in case a background process is lingering.
    let _ = Command::new("killall")
        .arg("mpg123")
        .output(); 
        
    println!("Checked for and terminated any running ffplay/mpg123 processes.");
    Ok(())
}

/// Starts a new audio stream using ffplay in a detached process.
fn start_ffplay_stream(url: &str) -> Result<(), Error> {
    // ffplay options:
    // -nodisp: Don't open a video window (critical for performance/headless Pi).
    // -autoexit: Exit the player process when playback is finished (or stream stops).
    // -loglevel quiet: Keep console output clean.
    Command::new("ffplay")
        .arg("-nodisp")
        .arg("-autoexit")
        .arg("-loglevel")
        .arg("quiet")
        .arg(url)
        .spawn()?; // Use spawn to run in the background and not block the web server
        
    Ok(())
}


// --- Handler Function ---

// Handles requests to /play_stream/{stream_id}
async fn play_stream(path: web::Path<u8>, data: web::Data<AppState>) -> impl Responder {
    let stream_id = path.into_inner();

    // Debug print added to verify routing
    println!("--- RECEIVED REQUEST FOR STREAM ID: {} ---", stream_id);
    
    // 1. Stop any currently playing stream (FFplay is simple: just kill it)
    if let Err(e) = stop_playback_command() {
        eprintln!("Error killing old processes: {}", e);
        return HttpResponse::InternalServerError().body(format!("Failed to stop old stream: {}", e));
    }

    // 2. Check for the special 'Stop' ID (99 in the HTML).
    if stream_id == 99 {
        println!("Received stop command.");
        return HttpResponse::Ok().body("Stopped");
    }

    // 3. Validate the stream ID and get the URL.
    let stream_url = match AUDIO_STREAMS.get(stream_id as usize) {
        Some(url) => url,
        None => {
            println!("Error: Invalid stream ID received: {}", stream_id);
            return HttpResponse::BadRequest().body(format!("Invalid stream ID: {}", stream_id));
        }
    };

    println!("Attempting to play stream ID: {} - {}", stream_id, stream_url);

    // 4. Start the new FFplay process
    match start_ffplay_stream(stream_url) {
        Ok(_) => {
            println!("Successfully started ffplay playback for: {}", stream_url);
            HttpResponse::Ok().body(format!("Playing stream: {}", stream_id))
        }
        Err(e) => {
            eprintln!("Failed to start ffplay: {}", e);
            HttpResponse::InternalServerError().body(format!("Failed to start audio player: {}", e))
        }
    }
}


// --- Main Application Setup ---

#[actix_web::main] // Use Actix's main macro for a cleaner async entry point
async fn main() -> std::io::Result<()> {
    
    println!("--- Pi Audio Stream Player (Rust/FFplay) ---");
    println!("Starting server on http://0.0.0.0:{}", LISTEN_PORT);
    println!("(You'll need 'ffplay' installed on the Raspberry Pi for audio playback!)");

    // Initialize application state
    let app_state = web::Data::new(AppState {
        _placeholder: Mutex::new(()),
    });

    HttpServer::new(move || {
        App::new()
            .app_data(app_state.clone()) // Pass shared state
            // Define the specific API route FIRST
            .route("/play_stream/{stream_id}", web::get().to(play_stream))
            .service(
                // Serves the index.html from the 'static' folder
                Files::new("/", "./static")
                    .index_file("index.html")
            )
    })
    .bind(("0.0.0.0", LISTEN_PORT))?
    .run()
    .await
}
