<?php
require __DIR__ . '/../lib/api.php';
require __DIR__ . '/../lib/html.php';

$name = trim(parse_url($_SERVER['REQUEST_URI'], PHP_URL_PATH), '/') ?: 'assignments';
if ($name === 'health') {
    foreach (glob(__DIR__ . '/../{lib,pages,public}/*.php', GLOB_BRACE) as $file) {
        // Compiling a file whose functions are already loaded is a fatal error.
        if (!opcache_is_script_cached($file)) {
            opcache_compile_file($file);
        }
    }
    exit("ok\n");
}
$file = __DIR__ . "/../pages/$name.php";
if (!preg_match('/^[a-z-]+$/', $name) || !is_file($file)) {
    http_response_code(404);
    exit("not found\n");
}
$page = require $file;
layout($page['title'], $page['body']());
