<?php
// Looks for a text in all memory of the machine it runs in. Run it as root, in a fork that is thrown away.
// php scan.php FIRST TAIL [CORE]: the text comes in two parts, so that this program does not find itself.
// Prints JSON. "found" is only good for "none" or "some": what it reads is copied, so it can count one place twice.
[$self, $first, $tail] = $argv;
$path = $argv[3] ?? '/proc/kcore';
$core = fopen($path, 'rb') ?: exit("cannot open $path\n");
stream_set_read_buffer($core, 0);
$head = fread($core, 64);
if (strlen($head) !== 64 || substr($head, 0, 5) !== "\x7fELF\x02") { fwrite(STDERR, "not a 64-bit core\n"); exit(2); }
$at = unpack('P', $head, 32)[1];
$count = unpack('v', $head, 56)[1];
fseek($core, $at);
$table = fread($core, 56 * $count);
$read = $found = $failed = 0;
for ($i = 0; $i < $count; $i++) {
    $one = unpack('Vtype/Vflags/Poffset/Pvirtual/Pphysical/Pfile/Pmemory', $table, 56 * $i);
    // Memory of the machine has a physical address. The kernel's maps of it have -1, and are huge.
    if ($one['type'] !== 1 || $one['physical'] === -1) { continue; }
    $before = '';
    for ($done = 0; $done < $one['file']; $done += strlen($piece)) {
        fseek($core, $one['offset'] + $done);
        $piece = fread($core, min(1 << 20, $one['file'] - $done));
        if ($piece === false || $piece === '') { $failed++; break; }
        $text = $before . $piece;
        for ($hit = 0; ($hit = strpos($text, $tail, $hit)) !== false; $hit++) {
            if ($hit > 0 && $text[$hit - 1] === $first) { $found++; }
        }
        $before = substr($text, -strlen($tail));
        $read += strlen($piece);
    }
}
echo json_encode(['mib_read' => $read >> 20, 'found' => $found, 'parts_not_read' => $failed]), "\n";
