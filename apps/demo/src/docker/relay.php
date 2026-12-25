// The wire between one version and the demo. It runs in the closed network of that version, and its own end is a
// pipe. Pages go to the app and the app's questions for data come out, at the same time, each connection under its
// number. It reads none of them and decides nothing.
//
// A message is its kind (1 byte), the number of a connection and a length (4 bytes each), then so many bytes.
//   r  ready: the app has taken this connection. With the number 0: the relay listens, and these are the names of
//      all that is up in this network. The demo wants nothing but `lo`
//   o  a new connection. The demo opens even ones, to the app, and the relay odd ones, from the app
//   b  bytes of a connection
//   x  it is over, in both directions
// `pipe.rs` is the other end. It runs with `php -r`, so there is no opening tag.

const PIECE = 65536;     // bytes in one message
const QUESTIONS = 4;     // from the app at once. Others wait at the door
const WAITS = 6 << 20;   // bytes for the app that it doesn't take. With more, the connection is over

$door = @stream_socket_server('tcp://127.0.0.1:9000', $number, $why);
if (!$door) {
    fwrite(STDERR, "the port for its questions is taken: $why\n");
    exit(1);
}
$network = net_get_interfaces();
if (!$network) {
    fwrite(STDERR, "it can't see its network\n");
    exit(1);
}
$up = array_keys(array_filter($network, static fn (array $one): bool => $one['up']));
foreach ([STDIN, STDOUT, $door] as $stream) {
    stream_set_blocking($stream, false);
}
$in = '';      // of a message that is not whole yet
$out = '';     // for the demo
[$sockets, $waits, $last] = [[], [], []];
$next = 1;

$says = static function (string $kind, int $number, string $bytes = '') use (&$out): void {
    $out .= pack('aNN', $kind, $number, strlen($bytes)) . $bytes;
};
$says('r', 0, implode(' ', $up));
$adds = static function (int $number, $socket) use (&$sockets, &$waits): void {
    stream_set_blocking($socket, false);
    stream_set_read_buffer($socket, 0);
    [$sockets[$number], $waits[$number]] = [$socket, ''];
};
$ends = static function (int $number) use (&$sockets, &$waits, &$last): void {
    if (isset($sockets[$number])) {
        fclose($sockets[$number]);
    }
    unset($sockets[$number], $waits[$number], $last[$number]);
};
$hears = static function (string $kind, int $number, string $bytes) use (&$sockets, &$waits, &$last, $says, $adds, $ends): void {
    if ($kind === 'o') {
        $socket = @stream_socket_client('tcp://127.0.0.1:80', $none, $why, 5);
        if ($socket) {
            $adds($number, $socket);
        }
        $says($socket ? 'r' : 'x', $number);
    } elseif (!isset($sockets[$number])) {
        // It was over here first, and the demo had not heard of it.
    } elseif ($kind === 'b') {
        $waits[$number] .= $bytes;
        if (strlen($waits[$number]) > WAITS) {
            $ends($number);
            $says('x', $number);
        }
    } elseif ($number % 2 === 1 && $waits[$number] !== '') {
        $last[$number] = true; // The app still gets the answer to its question.
    } else {
        $ends($number);
    }
};

while (true) {
    [$read, $write, $none] = [['pipe' => STDIN], $out === '' ? [] : ['pipe' => STDOUT], null];
    // While the demo takes nothing, nothing more is read for it, so nothing piles up here.
    if (strlen($out) < 4 * PIECE) {
        $read += array_diff_key($sockets, $last);
        if (count(array_filter(array_keys($sockets), static fn (int $number): bool => $number % 2 === 1)) < QUESTIONS) {
            $read['door'] = $door;
        }
    }
    $write += array_intersect_key($sockets, array_filter($waits, static fn (string $bytes): bool => $bytes !== ''));
    if (@stream_select($read, $write, $none, null) === false) {
        exit(1);
    }
    if (isset($write['pipe'])) {
        $sent = @fwrite(STDOUT, $out);
        if ($sent === false) {
            exit(0);
        }
        $out = substr($out, $sent);
    }
    if (isset($read['pipe'])) {
        $in .= $bytes = (string) fread(STDIN, 4 * PIECE);
        if ($bytes === '' && feof(STDIN)) {
            exit(0); // The demo is gone, however it ended.
        }
        while (strlen($in) >= 9) {
            ['kind' => $kind, 'number' => $number, 'length' => $length] = unpack('akind/Nnumber/Nlength', $in);
            if (strlen($in) < 9 + $length) {
                break;
            }
            $hears($kind, $number, substr($in, 9, $length));
            $in = substr($in, 9 + $length);
        }
    }
    if (isset($read['door']) && ($socket = @stream_socket_accept($door, 0))) {
        $adds($next, $socket);
        $says('o', $next);
        $next += 2;
    }
    unset($read['pipe'], $read['door'], $write['pipe']);
    foreach (array_intersect_key($write, $sockets) as $number => $socket) {
        $sent = @fwrite($socket, $waits[$number]);
        $waits[$number] = $sent === false ? '' : substr($waits[$number], $sent);
        if ($sent === false && !isset($last[$number])) {
            $says('x', $number);
        }
        if ($sent === false || (isset($last[$number]) && $waits[$number] === '')) {
            $ends($number);
        }
    }
    foreach ($read as $number => $socket) {
        if (!isset($sockets[$number])) {
            continue; // It ended a moment ago.
        }
        $bytes = (string) @fread($socket, PIECE);
        if ($bytes !== '') {
            $says('b', $number, $bytes);
        } elseif (feof($socket)) {
            $ends($number);
            $says('x', $number);
        }
    }
}
