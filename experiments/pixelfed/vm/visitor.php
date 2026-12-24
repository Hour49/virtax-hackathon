<?php

// What the visitor noor.visits gets from the running server: the newest 20 comments, and every picture of the three people.
// Each text on the command line is saved as a comment first. "pixelfed visit" runs this in the folder of the release.

require 'vendor/autoload.php';
(require 'bootstrap/app.php')->make(Illuminate\Contracts\Console\Kernel::class)->bootstrap();

// Laravel's own handler ends with status 0.
set_exception_handler(function (Throwable $e) {
    fwrite(STDERR, 'visit: '.$e->getMessage()."\n");
    exit(1);
});

use App\Models\User;
use Illuminate\Support\Facades\DB;
use Illuminate\Support\Facades\Http;

$site = getenv('APP_URL');
// The machine's own web server, whatever name an address has.
$web = fn () => Http::withOptions(['curl' => [CURLOPT_CONNECT_TO => ['::127.0.0.1:8080']]])->timeout(30)->throw();
$token = User::whereUsername('noor.visits')->sole()->createToken('visit', ['read', 'write'])->accessToken;
$api = fn () => $web()->baseUrl("$site/api/v1")->withToken($token)->acceptJson();

$pictures = $posts = [];
foreach (['morningcrust', 'pia.outdoors', 'noor.visits'] as $username) {
    $id = User::whereUsername($username)->sole()->profile_id;
    $pictures[] = $api()->get("accounts/$id")->json('avatar');
    foreach ($api()->get("accounts/$id/statuses", ['limit' => 40])->json() as $post) {
        $posts[] = $post['id'];
        foreach ($post['media_attachments'] as $media) {
            array_push($pictures, $media['url'], $media['preview_url']);
        }
    }
}

foreach (array_slice($argv, 1) as $text) {
    $api()->post('statuses', ['status' => $text, 'in_reply_to_id' => $posts[0]]);
    echo "saved $text\n"; // at once, because the server has confirmed it
}
// One by one, because Pixelfed's list of the comments below a post ends after the first 20.
foreach (DB::table('statuses')->whereNotNull('in_reply_to_id')->whereNull('deleted_at')->orderByDesc('id')->limit(20)->pluck('id') as $id) {
    echo 'comment '.trim(strip_tags($api()->get("statuses/$id")->json('content')))."\n";
}

foreach (array_unique($pictures) as $picture) {
    str_starts_with($picture, "$site/") || throw new Exception("a picture has the address of another server: $picture");
    $answer = $web()->get($picture);
    str_starts_with($answer->header('Content-Type'), 'image/') || throw new Exception("no picture: $picture");
    echo "picture $picture ".strlen($answer->body())."\n";
}
