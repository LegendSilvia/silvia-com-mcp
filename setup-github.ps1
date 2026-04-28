# setup-github.ps1
# Run this once from E:\Dev\silvia-com-mcp to:
#   1. Init git + make initial commit
#   2. Create private GitHub repo "silvia-com-mcp"
#   3. Push code
#   4. Build Tauri release (NSIS installer)
#   5. Create GitHub release v0.1.0 + upload installer

$ErrorActionPreference = "Stop"
Set-Location $PSScriptRoot

Write-Host "`n=== [1/5] Cleaning up & git init ===" -ForegroundColor Cyan

# Remove any stale git lock files left by a previous partial init
Get-ChildItem -Path ".git" -Filter "*.lock" -Recurse -ErrorAction SilentlyContinue | Remove-Item -Force
git init -b main
git config user.name "Chihuahua"
git config user.email "tanwa.tharathep@gmail.com"

Write-Host "`n=== Staging files ===" -ForegroundColor Cyan
git add .
git status --short

git commit -m "feat: initial commit — Silvia MCP overlay v0.1.0"

Write-Host "`n=== [2/5] Create private GitHub repo ===" -ForegroundColor Cyan

gh repo create silvia-com-mcp `
    --private `
    --description "Silvia — MCP-driven screen overlay companion for Claude Desktop" `
    --source=. `
    --remote=origin `
    --push

$ghUser = gh api user --jq .login
Write-Host "`n=== [3/5] Code pushed! ===" -ForegroundColor Green
Write-Host "Repo: https://github.com/$ghUser/silvia-com-mcp"

Write-Host "`n=== [4/5] Building Tauri release installer (grab a coffee, ~5 min) ===" -ForegroundColor Cyan

npm run tauri build

Write-Host "`n=== [5/5] Creating GitHub release v0.1.0 ===" -ForegroundColor Cyan

# Find the NSIS installer
$installer = Get-ChildItem -Path "src-tauri\target\release\bundle\nsis" -Filter "*.exe" -ErrorAction SilentlyContinue | Select-Object -First 1

if (-not $installer) {
    Write-Host "Could not find NSIS installer at src-tauri\target\release\bundle\nsis\" -ForegroundColor Red
    Write-Host "Build may have failed — check output above." -ForegroundColor Red
    exit 1
}

Write-Host "Found installer: $($installer.Name)"

gh release create v0.1.0 `
    $installer.FullName `
    --title "Silvia v0.1.0" `
    --notes "## Silvia v0.1.0 — Initial Release

**Silvia** is a tray-only Windows app that exposes a \`Message\` MCP tool to Claude Desktop.
Claude calls \`Message\`; Silvia draws a small overlay on your screen with a sticker, optional text bubble, and optional sound effect.

### Installation
1. Download the \`.exe\` installer below
2. Run it (installs for current user — no admin required)
3. Launch Silvia from Start menu — it lives in the system tray
4. Add stickers & sounds via the Silvia settings window
5. Point Claude Desktop's MCP config at Silvia

### Requirements
- Windows 10/11 x64
- Claude Desktop with MCP support" `
    --repo "$ghUser/silvia-com-mcp"

Write-Host "`n=== Done! ===" -ForegroundColor Green
Write-Host "Release: https://github.com/$ghUser/silvia-com-mcp/releases/tag/v0.1.0" -ForegroundColor Green
