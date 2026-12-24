<?php
declare(strict_types=1);

function h(string|int $value): string
{
    return htmlspecialchars((string) $value, ENT_QUOTES | ENT_SUBSTITUTE, 'UTF-8');
}

function valid_timestamp(mixed $value): bool
{
    if (!is_string($value) || !preg_match('/\A\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}Z\z/', $value)) {
        return false;
    }
    $date = DateTimeImmutable::createFromFormat('!Y-m-d\TH:i:s\Z', $value, new DateTimeZone('UTC'));
    return $date !== false && $date->format('Y-m-d\TH:i:s\Z') === $value;
}

function when(string $value): string
{
    if (!valid_timestamp($value)) {
        throw new DataFailure(false, false);
    }
    return (new DateTimeImmutable($value))->format('j M Y, H:i') . ' UTC';
}

// Pupils read how many days away a moment is. Everyone else reads the date.
function when_for(array $me, string $value): string
{
    $date = when($value);
    if ($me['person']['role'] !== 'pupil') {
        return $date;
    }
    // Compare calendar days, so that any time on the next day is "tomorrow".
    $today = new DateTimeImmutable(substr($me['now'], 0, 10) . 'T00:00:00Z');
    $day = new DateTimeImmutable(substr($value, 0, 10) . 'T00:00:00Z');
    $days = (int) $today->diff($day)->format('%r%a');
    $words = match (true) {
        $days === 0 => 'today',
        $days === 1 => 'tomorrow',
        $days === -1 => 'yesterday',
        $days > 1 => 'in ' . $days . ' days',
        default => -$days . ' days ago',
    };
    return $words . ', ' . substr($value, 11, 5) . ' UTC';
}

function posted(string $name): string
{
    $value = $_POST[$name] ?? '';
    return is_string($value) ? str_replace("\r\n", "\n", $value) : '';
}

function query_id(string $name): ?int
{
    $value = $_GET[$name] ?? '';
    return is_string($value) && preg_match('/\A[1-9][0-9]{0,15}\z/', $value) && (int) $value <= 9007199254740991 ? (int) $value : null;
}

function check_text(array &$errors, string $key, string $label, int $max): void
{
    $value = posted($key);
    $length = preg_match_all('/./us', $value);
    if (trim($value) === '') {
        $errors[$key] = 'Enter ' . strtolower($label) . '.';
    } elseif ($length === false || $length > $max) {
        $errors[$key] = $label . ' must be at most ' . $max . ' characters.';
    }
}

function form_start(string $action): void
{
    $form = $_SERVER['HTTP_X_APP_FORM_ID'] ?? '';
    if (!preg_match('/\A[0-9a-f]{32}\z/', $form)) {
        throw new DataFailure(true, false);
    }
    echo '<form method="post" action="' . h($action) . '" enctype="application/x-www-form-urlencoded">';
    echo '<input type="hidden" name="_form_id" value="' . h($form) . '">';
}

function field(string $key, string $label, array $errors, string $type = 'text', int $max = 512, string $hint = ''): void
{
    echo '<div class="field">'
        . '<label for="' . h($key) . '">' . h($label) . '</label>';
    if ($hint !== '') {
        echo '<p class="hint" id="' . h($key) . '-hint">' . h($hint) . '</p>';
    }
    field_error($key, $errors);
    $description = trim(($hint !== '' ? $key . '-hint ' : '') . (isset($errors[$key]) ? $key . '-error' : ''));
    $attributes = ' id="' . h($key) . '" name="' . h($key) . '" required maxlength="' . $max . '"'
        . ($description ? ' aria-describedby="' . h($description) . '"' : '')
        . (isset($errors[$key]) ? ' aria-invalid="true"' : '');
    if ($type === 'textarea') {
        echo '<textarea' . $attributes . ' rows="7">' . h(posted($key)) . '</textarea>';
    } else {
        echo '<input type="' . h($type) . '"' . $attributes . ' value="' . h(posted($key)) . '">';
    }
    echo '</div>';
}

function choices(string $key, string $label, array $options, array $errors): void
{
    echo '<div class="field">'
        . '<label for="' . h($key) . '">' . h($label) . '</label>';
    field_error($key, $errors);
    echo '<select id="' . h($key) . '" name="' . h($key) . '" required'
        . (isset($errors[$key]) ? ' aria-invalid="true" aria-describedby="' . h($key) . '-error"' : '') . '>';
    echo '<option value="">Choose ' . h(strtolower($label)) . '</option>';
    foreach ($options as $value => $text) {
        echo '<option value="' . h($value) . '"' . (posted($key) === (string) $value ? ' selected' : '') . '>' . h($text) . '</option>';
    }
    echo '</select>'
        . '</div>';
}

function field_error(string $key, array $errors): void
{
    if (isset($errors[$key])) {
        echo '<p class="field-error" id="' . h($key) . '-error">' . h($errors[$key]) . '</p>';
    }
}

function errors(array $errors): void
{
    if (!$errors) { return; }
    echo '<section class="error-summary" id="errors" tabindex="-1" autofocus aria-labelledby="error-title">'
        . '<h2 id="error-title">Please check this</h2>'
        . '<ul>';
    foreach ($errors as $key => $message) {
        echo '<li>';
        echo $key === 'save' ? h($message) : '<a href="#' . h($key) . '">' . h($message) . '</a>';
        echo '</li>';
    }
    echo '</ul>'
        . '</section>';
}

function save_or_error(callable $save, string $destination, array &$errors): void
{
    if ($errors) {
        http_response_code(422);
        return;
    }
    try {
        $save();
        header('Location: ' . $destination, true, 303);
        exit;
    } catch (DataFailure $error) {
        http_response_code($error->refused ? 403 : 502);
        $errors['save'] = $error->getMessage();
    }
}

function people(array $me): array
{
    $people = [$me['person']['id'] => $me['person']['name']];
    foreach ($me['classes'] as $class) {
        foreach (array_merge($class['pupils'], $class['teachers']) as $person) {
            $people[$person['id']] = $person['name'];
        }
    }
    foreach ($me['contacts'] as $contact) {
        $people[$contact['person']['id']] = $contact['person']['name'];
    }
    foreach ($me['children'] as $child) {
        $people[$child['id']] = $child['name'];
    }
    return $people;
}

function class_name(array $me, string $id): string
{
    foreach ($me['classes'] as $class) {
        if ($class['id'] === $id) { return $class['name']; }
    }
    throw new DataFailure(false, false);
}

function work_status(array $assignment, ?array $submission, string $now): string
{
    if ($submission !== null) {
        return $submission['submitted_at'] > $assignment['deadline'] ? 'Handed in late' : 'Handed in';
    }
    return $assignment['deadline'] < $now ? 'Not handed in · overdue' : 'Not handed in';
}

function badge(string $text): void
{
    $tone = str_contains($text, 'overdue') || str_contains($text, 'late') ? 'warning' : (str_starts_with($text, 'Handed in') ? 'done' : 'neutral');
    echo '<span class="badge ' . $tone . '">' . h($text) . '</span>';
}

function layout(string $title, array $me, array $pages, string $current, string $content, bool $error = false): void
{
    echo '<!doctype html>'
        . '<html lang="en">'
        . '<head>'
        . '<meta charset="utf-8">'
        . '<meta name="viewport" content="width=device-width, initial-scale=1">'
        . '<title>'
        . ($error ? 'Error: ' : '') . h($title) . ' · Classroom</title>'
        . '<link rel="stylesheet" href="/app.css">'
        . '</head>'
        . '<body>';
    echo '<a class="skip" href="#main">Skip to content</a>'
        . '<header class="top">'
        . '<a class="brand" href="/">'
        . '<span class="brand-mark" aria-hidden="true">C</span> Classroom'
        . '</a>';
    if ($me) {
        echo '<div class="identity">'
            . '<strong>' . h($me['person']['name']) . '</strong>'
            . '<span>' . h(ucfirst($me['person']['role'])) . '</span>'
            . '</div>';
    }
    echo '</header>'
        . '<div class="shell">'
        . '<nav aria-label="Main">'
        . '<p class="nav-label">YOUR CLASSROOM</p>';
    foreach ($pages as $name => $page) {
        if ($page['menu'] !== null && (!$me || in_array($me['person']['role'], $page['roles'], true))) {
            echo '<a href="/' . ($name === 'home' ? '' : h($name)) . '"'
                . ($name === $current ? ' aria-current="page"' : '') . '>' . h($page['menu']) . '</a>' . "\n";
        }
    }
    echo '</nav>'
        . '<main id="main" tabindex="-1">' . $content . '</main>'
        . '</div>'
        . '<footer>Classroom '
        . '<span>One place for schoolwork and conversations.</span>'
        . '</footer>'
        . '</body>'
        . '</html>';
}
