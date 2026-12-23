<?php
declare(strict_types=1);
require_once __DIR__ . '/../lib/api.php';
require_once __DIR__ . '/../lib/html.php';

$path = parse_url($_SERVER['REQUEST_URI'] ?? '/', PHP_URL_PATH);
if ($path === '/health' && ($_SERVER['REQUEST_METHOD'] ?? '') === 'GET') {
    header('Content-Type: application/json; charset=utf-8');
    $files = new RecursiveIteratorIterator(new RecursiveDirectoryIterator(dirname(__DIR__), FilesystemIterator::SKIP_DOTS));
    $warmed = 0;
    foreach ($files as $file) {
        if ($file->getExtension() === 'php') {
            $name = $file->getPathname();
            if (!function_exists('opcache_compile_file') || (!opcache_is_script_cached($name) && !@opcache_compile_file($name))) {
                http_response_code(503);
                echo '{"status":"unavailable"}';
                exit;
            }
            $warmed++;
        }
    }
    echo json_encode(['status' => 'ok', 'warmed' => $warmed], JSON_THROW_ON_ERROR);
    exit;
}

header('Content-Type: text/html; charset=utf-8');
$pages = [];
foreach (glob(__DIR__ . '/../pages/*.php') as $file) {
    $name = basename($file, '.php');
    if (preg_match('/\A[a-z-]+\z/', $name)) {
        $pages[$name] = require $file;
    }
}
uasort($pages, fn(array $a, array $b): int => $a['order'] <=> $b['order']);
$name = $path === '/' ? 'home' : substr((string) $path, 1);
$me = [];
$level = ob_get_level();
try {
    if (!in_array($_SERVER['REQUEST_METHOD'], ['GET', 'POST'], true)) {
        http_response_code(405);
        header('Allow: GET, POST');
        throw new RuntimeException('This page accepts links and form submissions only.');
    }
    if (!preg_match('/\A[a-z-]+\z/', $name) || !isset($pages[$name])) {
        http_response_code(404);
        throw new RuntimeException('We could not find this page. Use the menu to return to your classroom.');
    }
    $api = new DataApi();
    $me = $api->me();
    if (!in_array($me['person']['role'], $pages[$name]['roles'], true)) {
        http_response_code(403);
        throw new RuntimeException('This page is not available for your role. Use the menu to return to your classroom.');
    }
    if ($_SERVER['REQUEST_METHOD'] === 'POST' && (!isset($_SERVER['HTTP_X_APP_FORM_ID']) || posted('_form_id') !== $_SERVER['HTTP_X_APP_FORM_ID'])) {
        throw new DataFailure(true, true);
    }
    ob_start();
    $title = $pages[$name]['handler']($api, $me);
    $content = ob_get_clean();
    layout($title, $me, $pages, $name, $content, http_response_code() >= 400);
} catch (Throwable $error) {
    while (ob_get_level() > $level) { ob_end_clean(); }
    if ($error instanceof DataFailure) {
        http_response_code($error->refused ? 403 : 502);
        $message = $error->getMessage();
    } elseif (http_response_code() >= 400) {
        $message = $error->getMessage();
    } else {
        http_response_code(502);
        $message = 'We could not load this page. Please try opening it again.';
    }
    layout('Page unavailable', $me, $pages, $name, '<h1>Page unavailable</h1><div class="error-summary"><p>' . h($message) . '</p></div><p><a href="/">Return home</a></p>', true);
}
