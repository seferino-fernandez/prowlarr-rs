# Demo GIF for the README.
#
# Regenerate with `vhs assets/demo.tape` from the repository root, against a
# throwaway Prowlarr with two public indexers added, LinuxTracker first (so its
# ID is 1), and with PROWLARR_BASE_URL and PROWLARR_API_KEY exported in the
# calling shell. The searches query LinuxTracker for Linux ISOs.

Output assets/demo.gif

Require prowlarr
Require jq

Set Shell "bash"
Set FontSize 16
Set Width 1280
Set Height 560
Set Padding 24
Set TypingSpeed 40ms
Set Theme "Catppuccin Mocha"

Hide
Type "export PS1='$ ' && clear"
Enter
Show

Type "prowlarr indexers list"
Sleep 500ms
Enter
Sleep 3s

Type "clear && prowlarr indexers triage"
Sleep 500ms
Enter
Sleep 4s

Type "clear && prowlarr releases search --query slackware --indexer-id 1"
Sleep 500ms
Enter
Sleep 5s

Type `clear && prowlarr -o json releases search --query archlinux --indexer-id 1 | jq -r '.[:10][] | [.seeders, .title] | @tsv'`
Sleep 500ms
Enter
Sleep 6s
