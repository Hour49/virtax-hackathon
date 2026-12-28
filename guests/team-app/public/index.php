<?php
declare(strict_types=1);
require_once __DIR__ . '/../lib/api.php';
require_once __DIR__ . '/../lib/html.php';
require_once __DIR__ . '/../lib/workspace.php';
require_once __DIR__ . '/../lib/layout.php';
require_once __DIR__ . '/../lib/pages.php';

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
$space = null;
$level = ob_get_level();
try {
    [$libraries, $reserved] = load_libraries();
    [$pages, $failed] = load_pages($libraries, $reserved);
    if ($health) {
        if ($failed || in_array(false, $libraries, true)) { throw new PageError('A page could not be loaded.', 503); }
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
        throw new PageError('We could not find this page. Use the menu to go on.', 404);
    }
    $api = new DataApi();
    $space = new Workspace($api, $api->me());
    if (!array_intersect($space->roles(), $pages[$name]['roles'])) {
        throw new PageError('This page is not for your role. Use the menu to go on.', 403);
    }
    if ($_SERVER['REQUEST_METHOD'] === 'POST'
        && (!isset($_SERVER['HTTP_X_APP_FORM_ID']) || posted('_form_id') !== $_SERVER['HTTP_X_APP_FORM_ID'])) {
        throw new DataFailure(true, true);
    }
    ob_start();
    $title = $pages[$name]['handler']($space);
    $content = ob_get_clean();
    layout($title, $space, $pages, $name, $content, http_response_code() >= 400);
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
    page_heading('Page unavailable');
    echo '<div class="error-summary">';
    echo '<p>' . h($message) . '</p>';
    echo '</div>';
    echo '<p>';
    echo '<a class="button" href="/">Return home</a>';
    echo '</p>';
    layout('Page unavailable', $space, $pages, $name, ob_get_clean(), true);
}
