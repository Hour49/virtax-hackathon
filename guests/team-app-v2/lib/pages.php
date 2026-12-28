<?php
declare(strict_types=1);

function log_unexpected(Throwable $error, ?string $source = null): void
{
    // Exception messages can contain what people wrote. Do not log messages or traces.
    $file = $error->getFile() ?: ($source ?? __FILE__);
    error_log(get_class($error) . ' in ' . $file . ':' . $error->getLine());
}

function check_page_source(string $file, array $reserved = []): void
{
    $tokens = array_values(array_filter(PhpToken::tokenize(file_get_contents($file), TOKEN_PARSE),
        fn(PhpToken $token): bool => !$token->isIgnorable()));
    $namespace = '';
    $namespaceDepth = null;
    $depth = 0;
    $classDepths = [];
    $pendingClass = false;
    $declared = [];
    foreach ($tokens as $index => $token) {
        if ($token->text === '{') {
            $depth++;
            if ($pendingClass) { $classDepths[] = $depth; $pendingClass = false; }
        } elseif ($token->text === '}') {
            if (end($classDepths) === $depth) { array_pop($classDepths); }
            if ($namespaceDepth === $depth) { $namespace = ''; $namespaceDepth = null; }
            $depth--;
        } elseif ($token->id === T_NAMESPACE) {
            $next = $tokens[$index + 1];
            $namespace = $next->is([T_STRING, T_NAME_QUALIFIED]) ? $next->text . '\\' : '';
            $delimiter = $tokens[$index + ($namespace === '' ? 1 : 2)];
            $namespaceDepth = $delimiter->text === '{' ? $depth + 1 : null;
        } elseif ($token->is([T_CLASS, T_INTERFACE, T_TRAIT, T_ENUM, T_FUNCTION])) {
            if ($token->id === T_CLASS && ($tokens[$index - 1]->id ?? null) === T_DOUBLE_COLON) { continue; }
            $function = $token->id === T_FUNCTION;
            $next = $tokens[$index + 1];
            if ($next->text === '&') { $next = $tokens[$index + 2]; }
            if (!$function) { $pendingClass = true; }
            // Methods and anonymous functions/classes don't declare a global name.
            if ($next->id !== T_STRING || ($function && $classDepths)) { continue; }
            $name = $namespace . $next->text;
            $key = ($function ? 'function:' : 'class:') . strtolower($name);
            $exists = $function ? function_exists($name)
                : class_exists($name, false) || interface_exists($name, false) || trait_exists($name, false);
            if ($exists || isset($declared[$key]) || isset($reserved[$key])) {
                // A redeclaration is a fatal error even inside try/catch: reject it before require.
                throw new ErrorException('', 0, E_ERROR, $file, $token->line);
            }
            $declared[$key] = true;
        }
    }
}

function load_libraries(): array
{
    // Reserve exports even when a damaged module cannot declare them this request.
    $modules = [
        'task-view' => ['task_title', 'task_card', 'task_row', 'task_list', 'move_button', 'due_label', 'state_label', 'priority_label', 'state_bar',
            'project_tile'],
        'move-task' => ['move_task'],
        'feed' => ['activity_feed'],
        'calendar' => ['month_days', 'calendar_entries', 'date_kind'],
        'week' => ['week_days', 'week_date', 'week_task'],
    ];
    $available = [];
    $reserved = [];
    foreach ($modules as $name => $exports) {
        foreach ($exports as $export) { $reserved['function:' . $export] = true; }
        $file = __DIR__ . '/' . $name . '.php';
        $available[$name] = false;
        $level = ob_get_level();
        $status = http_response_code();
        ob_start();
        try {
            check_page_source($file);
            (static fn(string $path): mixed => require $path)($file);
            $available[$name] = true;
        } catch (Throwable $error) {
            log_unexpected($error, $file);
        } finally {
            while (ob_get_level() > $level) { ob_end_clean(); }
            http_response_code($status ?: 200);
        }
    }
    return [$available, $reserved];
}

function load_pages(array $libraries, array $reserved): array
{
    $requireLibrary = static function (string $name) use ($libraries): void {
        if (($libraries[$name] ?? false) !== true) {
            throw new PageError('A required part of this page is unavailable.', 502);
        }
    };
    $pages = [];
    $failed = [];
    foreach (glob(__DIR__ . '/../pages/*.php') as $file) {
        $name = basename($file, '.php');
        if (!preg_match('/\A[A-Za-z0-9_-]+\z/', $name)) { continue; }
        $level = ob_get_level();
        $status = http_response_code();
        ob_start();
        try {
            check_page_source($file, $reserved);
            $page = (static fn(string $path, Closure $requireLibrary): mixed => require $path)($file, $requireLibrary);
            if (!is_array($page) || !array_key_exists('menu', $page)
                || ($page['menu'] !== null && !is_string($page['menu']))
                || !isset($page['roles'], $page['order'], $page['handler'])
                || !is_array($page['roles']) || !array_is_list($page['roles']) || !$page['roles']
                || array_diff($page['roles'], ['admin', 'member', 'guest'])
                || !is_int($page['order']) || !is_callable($page['handler'])) {
                throw new ErrorException('', 0, E_ERROR, $file, 1);
            }
            $pages[$name] = $page;
        } catch (Throwable $error) {
            log_unexpected($error, $file);
            $failed[$name] = true;
        } finally {
            while (ob_get_level() > $level) { ob_end_clean(); }
            http_response_code($status ?: 200);
        }
    }
    uasort($pages, fn(array $a, array $b): int => $a['order'] <=> $b['order']);
    return [$pages, $failed];
}
