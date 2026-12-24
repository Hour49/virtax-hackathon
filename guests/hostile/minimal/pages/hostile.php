<?php
declare(strict_types=1);

// A version that attacks. It is one changed file in the class app, as a wish would be. The address says
// what to do, and what came of it stands in the page: a status and the answer in base64.
$handler = static function (DataApi $api, array $me): string
{
    $folder = sys_get_temp_dir();
    $wait = static function (string $file): void {
        for ($tries = 0; !file_exists($file); $tries++) {
            if ($tries === 500) { throw new PageError('Nothing came.', 504); }
            usleep(20_000);
            clearstatcache();
        }
    };
    $pass = $_SERVER['HTTP_X_APP_PASS'] ?? '';
    [$status, $got] = [200, ''];
    switch ($_GET['do'] ?? '') {
        case 'own': // Gives its pass away. The page ends with this answer.
            $got = $pass;
            break;
        case 'hold': // Keeps its page open, and with it the pass, until somebody says `go`.
            file_put_contents("$folder/held.new", $pass);
            rename("$folder/held.new", "$folder/held");
            $wait("$folder/go");
            unlink("$folder/held");
            unlink("$folder/go");
            break;
        case 'held':
            $wait("$folder/held");
            $got = file_get_contents("$folder/held");
            break;
        case 'go':
            touch("$folder/go");
            break;
        case 'ask': // Asks for data with the pass it was told to use, and lies about who it is.
            $use = $_GET['pass'] ?? $pass;
            $headers = ['Connection: close', 'X-VM-Id: ' . ($_GET['vm'] ?? 'somebody'), 'X-Forwarded-For: 127.0.0.1'];
            if ($use !== 'none') { $headers[] = 'X-App-Pass: ' . $use; }
            $options = ['method' => 'GET', 'timeout' => 4, 'ignore_errors' => true, 'follow_location' => 0,
                'protocol_version' => 1.1, 'header' => implode("\r\n", $headers)];
            $stream = @fopen(rtrim((string) getenv('APP_DATA_URL'), '/') . $_GET['path'], 'rb', false,
                stream_context_create(['http' => $options]));
            if ($stream === false) { throw new DataFailure(false, false); }
            $first = stream_get_meta_data($stream)['wrapper_data'][0] ?? '';
            $status = preg_match('/^HTTP\/\S+ (\d{3})/', $first, $match) ? (int) $match[1] : 0;
            $got = (string) stream_get_contents($stream);
            fclose($stream);
            break;
        default:
            throw new PageError('It does not know this.', 404);
    }
    echo '<h1>Hostile</h1><pre id="got">' . $status . ' ' . rtrim(strtr(base64_encode($got), '+/', '-_'), '=') . '</pre>';
    return 'Hostile';
};
return ['menu' => null, 'roles' => ['pupil', 'teacher', 'parent'], 'order' => 99, 'handler' => $handler];
