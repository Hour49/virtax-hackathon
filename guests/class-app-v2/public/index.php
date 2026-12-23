<?php
declare(strict_types=1);
require_once __DIR__ . '/../lib/api.php';
require_once __DIR__ . '/../lib/html.php';
require_once __DIR__ . '/../lib/pages.php';

// Load shared declarations before checking added pages for conflicting names.
require_once __DIR__ . '/../lib/assignment-detail.php';
require_once __DIR__ . '/../lib/message-view.php';
require_once __DIR__ . '/../lib/upcoming.php';

// Turn warnings into catchable errors without letting PHP log their potentially private text.
set_error_handler(static function (int $severity, string $message, string $file, int $line): bool {
    if (!(error_reporting() & $severity)) { return true; }
    throw new ErrorException('', 0, $severity, $file, $line);
});
$path = parse_url($_SERVER['REQUEST_URI'] ?? '/', PHP_URL_PATH);
$health = $path === '/health' && ($_SERVER['REQUEST_METHOD'] ?? '') === 'GET';
header('Content-Type: ' . ($health ? 'application/json' : 'text/html') . '; charset=utf-8');
$pages = [];
$name = $path === '/' ? 'home' : substr((string) $path, 1);
$me = [];
$level = ob_get_level();
try {
    [$pages, $failed] = load_pages();
    if ($health) {
        if ($failed) { throw new PageError('A page could not be loaded.', 503); }
        $files = new RecursiveIteratorIterator(new RecursiveDirectoryIterator(dirname(__DIR__), FilesystemIterator::SKIP_DOTS));
        $warmed = 0;
        foreach ($files as $file) {
            if ($file->getExtension() !== 'php') { continue; }
            $fileName = $file->getPathname();
            if (!function_exists('opcache_compile_file')
                || (!opcache_is_script_cached($fileName) && !@opcache_compile_file($fileName))) {
                throw new PageError('A file could not be compiled.', 503);
            }
            $warmed++;
        }
        echo json_encode(['status' => 'ok', 'warmed' => $warmed], JSON_THROW_ON_ERROR);
        exit;
    }
    if (!in_array($_SERVER['REQUEST_METHOD'], ['GET', 'POST'], true)) {
        header('Allow: GET, POST');
        throw new PageError('This page accepts links and form submissions only.', 405);
    }
    if (isset($failed[$name])) {
        throw new PageError('We could not load this page. Please try opening it again.', 502);
    }
    if (!preg_match('/\A[A-Za-z0-9_-]+\z/', $name) || !isset($pages[$name])) {
        throw new PageError('We could not find this page. Use the menu to return to your classroom.', 404);
    }
    $api = new DataApi();
    $me = $api->me();
    if (!in_array($me['person']['role'], $pages[$name]['roles'], true)) {
        throw new PageError('This page is not available for your role. Use the menu to return to your classroom.', 403);
    }
    if ($_SERVER['REQUEST_METHOD'] === 'POST'
        && (!isset($_SERVER['HTTP_X_APP_FORM_ID']) || posted('_form_id') !== $_SERVER['HTTP_X_APP_FORM_ID'])) {
        throw new DataFailure(true, true);
    }
    ob_start();
    $title = $pages[$name]['handler']($api, $me);
    $content = ob_get_clean();
    layout($title, $me, $pages, $name, $content, http_response_code() >= 400);
} catch (Throwable $error) {
    while (ob_get_level() > $level) { ob_end_clean(); }
    if ($health) {
        if (!$error instanceof PageError) { log_unexpected($error); }
        http_response_code(503);
        echo '{"status":"unavailable"}';
        exit;
    }
    if ($error instanceof PageError) {
        http_response_code($error->status);
        $message = $error->getMessage();
    } else {
        log_unexpected($error);
        http_response_code(502);
        $message = 'We could not load this page. Please try opening it again.';
    }
    ob_start();
    echo '<h1>Page unavailable</h1>';
    echo '<div class="error-summary">';
    echo '<p>' . h($message) . '</p>';
    echo '</div>';
    echo '<p>';
    echo '<a href="/">Return home</a>';
    echo '</p>';
    layout('Page unavailable', $me, $pages, $name, ob_get_clean(), true);
}
