# Local desktop app on Tauri with one SQLite file

ProjectDesk serves one PM on one machine, offline, with an Excel file as the sharing channel. We chose a Tauri 2 desktop app with all data in a single local SQLite file over a self-hosted web app (needs a server and sign-in for one user) or Electron (much larger bundle, same capabilities). Sign-in, permissions and real-time collaboration are deliberately out of scope; adding them later means a server and a sync story, not a tweak.
