#!/bin/sh
# sudo asks this program for the administrator password (SUDO_ASKPASS, set when the app
# runs Homebrew). It starts the app with the hidden ask-password command, which answers sudo only.
exec "$(dirname "$0")/../MacOS/PwareCleaner" ask-password
