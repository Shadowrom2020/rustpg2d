// What a sign or a notice board says where it stands: its Text in the map's Inspector
// (self_text()). A placed one with an event of its own leaves its text empty.
fn read_placed_text() {
    let t = self_text();
    if t != "" {
        say(t);
    }
}
