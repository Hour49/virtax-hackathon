<?php

// Three invented people and their photos, for any Pixelfed release. lab.sh runs this inside the app container.
// It only uses Pixelfed's own command and API, so each release stores the data in its own way.

require 'vendor/autoload.php';
(require 'bootstrap/app.php')->make(Illuminate\Contracts\Console\Kernel::class)->bootstrap();

// Laravel's own handler prints an error and then ends with status 0, so a broken seed would look finished.
set_exception_handler(function (Throwable $e) {
    fwrite(STDERR, 'seed: '.$e->getMessage()."\n");
    exit(1);
});

use App\Models\Avatar;
use App\Models\Media;
use App\Models\User;
use Illuminate\Support\Facades\Artisan;
use Illuminate\Support\Facades\Http;

// bread: how many, width, height, crust colour, cuts. hills: sky, hills, height of the sun.
const PEOPLE = [
    'morningcrust' => [
        'name' => 'Morning Crust Bakery',
        'bio' => 'Small bakery by the harbour. Everything comes out of one wood oven.',
        'photos' => [
            ['Sourdough, baked at five this morning', 'A round sourdough loaf with three cuts', 'bread', [1, 640, 560, 0xA8642A, 3]],
            ['Baguettes, still warm', 'Four long baguettes side by side', 'bread', [4, 170, 860, 0xC98A3C, 5]],
            ['Milk rolls for the weekend', 'Nine small golden rolls', 'bread', [9, 230, 210, 0xD9A350, 1]],
            ['Dark rye, the one that sells out first', 'Two dark rye loaves', 'bread', [2, 380, 620, 0x5E3A20, 4]],
            ['Poppy seed buns', 'Four round buns', 'bread', [4, 350, 330, 0xC27B36, 0]],
            ['The big country loaf', 'One wide country loaf with five cuts', 'bread', [1, 880, 520, 0x8C5426, 5]],
            ['Breadsticks for soup days', 'Six thin breadsticks', 'bread', [6, 90, 820, 0xD6A055, 0]],
            ['Cinnamon knots', 'Nine dark cinnamon knots', 'bread', [9, 250, 250, 0x9A5B2B, 2]],
            ['First batch of the day', 'Two golden loaves', 'bread', [2, 400, 480, 0xC98F45, 2]],
        ],
        'follows' => ['pia.outdoors'],
    ],
    'pia.outdoors' => [
        'name' => 'Pia Outdoors',
        'bio' => 'Hills, lakes and far too early mornings.',
        'photos' => [
            ['Up before the sun', 'Purple hills before sunrise', 'hills', [0x4B3F72, 0x2A2344, 820]],
            ['Fog over the valley', 'Grey hills in fog', 'hills', [0xB9C4CC, 0x6F7F88, 420]],
            ['Lunch with a view', 'Green hills under a blue sky', 'hills', [0x8EC5E8, 0x4C8C4A, 260]],
            ['Autumn on the ridge', 'Orange hills in autumn', 'hills', [0xF2D6A2, 0xB5612B, 380]],
            ['Last light', 'Dark hills under a red sky', 'hills', [0xE2725B, 0x5A2A3C, 640]],
        ],
        'follows' => ['morningcrust'],
    ],
    'noor.visits' => [
        'name' => 'Noor',
        'bio' => 'Here to look around.',
        'photos' => [],
        'follows' => ['morningcrust'],
    ],
];

function bread(GdImage $im, int $count, int $w, int $h, int $crust, int $cuts): void
{
    imagefill($im, 0, 0, 0xEFE3D0);
    imagefilledrectangle($im, 60, 60, 1020, 1020, 0xB98A5A);
    $columns = $count > 4 ? ($count === 6 ? 6 : 3) : ($h > 700 ? $count : min($count, 2));
    $rows = (int) ceil($count / $columns);
    for ($i = 0; $i < $count; $i++) {
        $x = (int) (60 + 960 * ($i % $columns + 0.5) / $columns);
        $y = (int) (60 + 960 * (intdiv($i, $columns) + 0.5) / $rows);
        imagefilledellipse($im, $x + 10, $y + 14, $w, $h, 0x8E6339);
        imagefilledellipse($im, $x, $y, $w, $h, $crust);
        imagesetthickness($im, 14);
        for ($c = 1; $c <= $cuts; $c++) {
            $cy = (int) ($y - $h / 2 + $h * $c / ($cuts + 1));
            imageline($im, $x - intdiv($w, 5), $cy + 18, $x + intdiv($w, 5), $cy - 18, 0xF3DDB3);
        }
    }
}

function hills(GdImage $im, int $sky, int $hill, int $sun): void
{
    imagefill($im, 0, 0, $sky);
    imagefilledellipse($im, 760, $sun, 190, 190, 0xFFF1C9);
    foreach ([[620, 90, 0.004, 70], [760, 70, 0.006, 35], [900, 50, 0.009, 0]] as [$base, $swing, $step, $light]) {
        $colour = imagecolorallocate($im, ...array_map(fn ($shift) => min(255, ($hill >> $shift & 255) + $light), [16, 8, 0]));
        for ($x = 0; $x < 1080; $x++) {
            imageline($im, $x, (int) ($base + $swing * sin($x * $step + $base)), $x, 1080, $colour);
        }
    }
}

function photo(string $motif, array $look): string
{
    $im = imagecreatetruecolor(1080, 1080);
    imageantialias($im, true);
    $motif($im, ...$look);
    ob_start();
    imagejpeg($im, null, 88);

    return ob_get_clean();
}

function account(string $username, string $name, string $admin = 'false'): User
{
    Artisan::call('user:create', ['--name' => $name, '--username' => $username, '--email' => $username.'@'.'example.test',
        '--password' => getenv('LAB_PASSWORD') ?: throw new Exception('LAB_PASSWORD is not set'), '--is_admin' => $admin, '--confirm_email' => 1]);

    return User::whereUsername($username)->sole();
}

function waitFor(string $what, callable $ready): void
{
    for ($until = time() + 120; ! $ready(); usleep(250_000)) {
        time() < $until || throw new Exception("gave up after 2 minutes waiting for $what");
    }
}

User::exists() && throw new Exception('this server already has people, start from empty volumes');

// An admin first, as in Pixelfed's setup guide. It also takes user ID 1, which can't use the API: the tokens come from
// API client 1, and Passport takes a token with two equal IDs for one that belongs to no user.
account('site.owner', 'Site owner', 'true');

$api = [];
foreach (PEOPLE as $username => $person) {
    $token = account($username, $person['name'])->createToken('seed', ['read', 'write', 'follow'])->accessToken;
    $api[$username] = fn () => Http::baseUrl('http://127.0.0.1:8080/api/v1')->withToken($token)->acceptJson()->timeout(60)->throw();
}
// Pixelfed creates the avatar row in a background job, and quietly ignores an upload that comes earlier.
waitFor('the avatars', fn () => Avatar::count() === count(PEOPLE) + 1);

foreach (PEOPLE as $username => $person) {
    $request = $api[$username]();
    if ($person['photos']) {
        $request->attach('avatar', photo(...array_slice($person['photos'][0], 2)), 'avatar.jpg');
    }
    $request->post('accounts/update_credentials', ['note' => $person['bio']]);
    foreach ($person['follows'] as $other) {
        $api[$username]()->post('accounts/'.User::whereUsername($other)->sole()->profile_id.'/follow');
    }
}

for ($i = 0; $i < max(array_map(fn ($person) => count($person['photos']), PEOPLE)); $i++) {
    foreach (PEOPLE as $username => $person) {
        if (isset($person['photos'][$i])) {
            [$caption, $description, $motif, $look] = $person['photos'][$i];
            $media = $api[$username]()->attach('file', photo($motif, $look), 'photo.jpg')->post('media', ['description' => $description])->json('id');
            $api[$username]()->post('statuses', ['status' => $caption, 'media_ids' => [$media]]);
        }
    }
}
waitFor('the thumbnails', fn () => ! Media::whereNull('processed_at')->exists());

foreach (PEOPLE as $username => $person) {
    $expected = count($person['photos']) + array_sum(array_map(fn ($other) => count(PEOPLE[$other]['photos']), $person['follows']));
    waitFor("$username's home feed", fn () => count($api[$username]()->get('timelines/home', ['limit' => 40])->json()) === $expected);
    echo "$username: ".count($person['photos'])." photos, $expected in the home feed\n";
}
