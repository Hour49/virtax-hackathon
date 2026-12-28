<?php
declare(strict_types=1);

function h(string|int $value): string
{
    return htmlspecialchars((string) $value, ENT_QUOTES | ENT_SUBSTITUTE, 'UTF-8');
}

function valid_moment(mixed $value, string $shape): bool
{
    if (!is_string($value)) { return false; }
    $date = DateTimeImmutable::createFromFormat('!' . $shape, $value, new DateTimeZone('UTC'));
    return $date !== false && $date->format($shape) === $value;
}

function valid_timestamp(mixed $value): bool
{
    return valid_moment($value, 'Y-m-d\TH:i:s\Z');
}

function valid_day(mixed $value): bool
{
    return valid_moment($value, 'Y-m-d');
}

// "31 Dec 2026, 09:00 UTC"
function when(string $value): string
{
    return (new DateTimeImmutable($value))->format('j M Y, H:i') . ' UTC';
}

// "Thu 31 Dec", and with the year if the day is more than half a year away.
function day(string $value, string $now): string
{
    $date = new DateTimeImmutable(substr($value, 0, 10));
    return $date->format($date->diff(new DateTimeImmutable(substr($now, 0, 10)))->days > 183 ? 'D j M Y' : 'D j M');
}

// The day that is this many days after now, or before it with -7, as 2026-12-31.
function day_after(string $now, int $days): string
{
    return (new DateTimeImmutable(substr($now, 0, 10)))->modify($days . ' days')->format('Y-m-d');
}

function posted(string $name): string
{
    $value = $_POST[$name] ?? '';
    return is_string($value) ? str_replace("\r\n", "\n", $value) : '';
}

function posted_id(string $name): int
{
    return preg_match('/\A[1-9][0-9]{0,14}\z/', posted($name)) ? (int) posted($name) : 0;
}

function query_id(string $name): int
{
    $value = $_GET[$name] ?? '';
    return is_string($value) && preg_match('/\A[1-9][0-9]{0,14}\z/', $value) ? (int) $value : 0;
}

function query_word(string $name): string
{
    $value = $_GET[$name] ?? '';
    return is_string($value) && preg_match('/\A[a-z0-9-]{1,64}\z/', $value) ? $value : '';
}

function only_links(): void
{
    if ($_SERVER['REQUEST_METHOD'] !== 'GET') { throw new PageError('Open this page using a link.', 405); }
}

function check_text(array &$errors, string $key, string $label, int $max, bool $optional = false): void
{
    $value = posted($key);
    if (trim($value) === '' && !$optional) {
        $errors[$key] = 'Enter ' . lcfirst($label) . '.';
    } elseif (!preg_match('//u', $value) || strlen($value) > $max) {
        $errors[$key] = $label . ' is too long. Use at most ' . $max . ' letters.';
    }
}

function check_choice(array &$errors, string $key, string $label, array $options): void
{
    if (!array_key_exists(posted($key), $options)) { $errors[$key] = 'Choose ' . lcfirst($label) . '.'; }
}

function form_start(string $action, string $class = ''): void
{
    $form = $_SERVER['HTTP_X_APP_FORM_ID'] ?? '';
    if (!preg_match('/\A[0-9a-f]{32}\z/', $form)) { throw new DataFailure(true, false); }
    echo '<form method="post" action="' . h($action) . '" enctype="application/x-www-form-urlencoded"' . ($class ? ' class="' . h($class) . '"' : '') . '>';
    hidden('_form_id', $form);
}

function hidden(string $name, string|int $value): void
{
    echo '<input type="hidden" name="' . h($name) . '" value="' . h($value) . '">';
}

function field_start(string $key, string $label, array $errors, string $hint, string $id = ''): string
{
    $id = $id ?: $key;
    echo '<div class="field">';
    echo '<label for="' . h($id) . '">' . h($label) . '</label>';
    if ($hint !== '') { echo '<p class="hint" id="' . h($id) . '-hint">' . h($hint) . '</p>'; }
    if (isset($errors[$key])) { echo '<p class="field-error" id="' . h($id) . '-error">' . h($errors[$key]) . '</p>'; }
    $described = trim(($hint !== '' ? $id . '-hint ' : '') . (isset($errors[$key]) ? $id . '-error' : ''));
    return ' id="' . h($id) . '" name="' . h($key) . '"' . ($described ? ' aria-describedby="' . h($described) . '"' : '')
        . (isset($errors[$key]) ? ' aria-invalid="true"' : '');
}

function field(string $key, string $label, array $errors, string $type = 'text', int $max = 200, string $hint = '', bool $required = true): void
{
    $attributes = field_start($key, $label, $errors, $hint) . ($required ? ' required' : '');
    if ($type === 'textarea') {
        echo '<textarea' . $attributes . ' maxlength="' . $max . '" rows="5">' . h(posted($key)) . '</textarea>';
    } else {
        echo '<input type="' . h($type) . '"' . $attributes . ($type === 'text' ? ' maxlength="' . $max . '"' : '') . ' value="' . h(posted($key)) . '">';
    }
    echo '</div>';
}

// $options is value => text. An empty value, such as '' => 'Nobody yet', has to be one of them if it is allowed.
function choices(string $key, string $label, array $options, array $errors, string|int $chosen, string $hint = '', string $id = ''): void
{
    $attributes = field_start($key, $label, $errors, $hint, $id);
    echo '<div class="select">';
    echo '<select' . $attributes . '>';
    foreach ($options as $value => $text) {
        echo '<option value="' . h($value) . '"' . ((string) $chosen === (string) $value ? ' selected' : '') . '>' . h($text) . '</option>';
    }
    echo '</select>';
    echo '</div>';
    echo '</div>';
}

function errors(array $errors): void
{
    if (!$errors) { return; }
    echo '<section class="error-summary" id="errors" tabindex="-1" autofocus aria-labelledby="error-title">';
    echo '<h2 id="error-title">Please check this</h2>';
    echo '<ul>';
    foreach ($errors as $key => $message) {
        echo '<li>';
        echo $key === 'save' ? h($message) : '<a href="#' . h($key) . '">' . h($message) . '</a>';
        echo '</li>';
    }
    echo '</ul>';
    echo '</section>';
}

// Saves, then opens $destination. If that fails, the message goes into $errors and the page is shown again.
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
    } catch (DataFailure | ChangedMeanwhile $error) {
        http_response_code($error->status);
        $errors['save'] = $error->getMessage();
    }
}

function empty_state(string $title, string $text): void
{
    echo '<div class="empty">';
    echo '<p class="empty-title">' . h($title) . '</p>';
    echo '<p>' . h($text) . '</p>';
    echo '</div>';
}

function page_heading(string $title, string $above = '', string $lead = ''): void
{
    if ($above !== '') { echo '<p class="above">' . h($above) . '</p>'; }
    echo '<h1>' . h($title) . '</h1>';
    if ($lead !== '') { echo '<p class="lead">' . h($lead) . '</p>'; }
}
