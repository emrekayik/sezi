function run(args) {
    const kind = args[0], value = args[1]
    const events = Application('System Events')
    if (kind === 'key' && value === 'command space') {
        events.keyCode(49, {using: 'command down'})
        return
    }
    const front = events.applicationProcesses.whose({frontmost: true})()[0]
    if (/terminal|iterm|ghostty|warp|wezterm|alacritty|kitty/i.test(front.name())) {
        throw Error('Refusing to send input to a terminal.')
    }
    if (kind === 'text') {
        events.keystroke(value)
    } else if (value.startsWith('command ')) {
        events.keystroke(value.slice(-1), {using: 'command down'})
    } else {
        events.keyCode({escape: 53, tab: 48, space: 49, return: 36}[value])
    }
}
