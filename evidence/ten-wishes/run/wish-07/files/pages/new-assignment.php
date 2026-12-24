<?php
declare(strict_types=1);

$handler = static function (DataApi $api, array $me): string
{
    $errors = [];
    $old = null;
    if ($_SERVER['REQUEST_METHOD'] === 'GET' && isset($_GET['from'])) {
        $from = query_id('from');
        $old = current(array_filter($api->assignments(), fn(array $a): bool => $a['id'] === $from)) ?: null;
        if ($old === null) {
            throw new PageError('This task is not available. Choose another old task from the menu.', 404);
        }
    }
    if ($_SERVER['REQUEST_METHOD'] === 'POST') {
        foreach (['title' => ['Title', 512], 'instructions' => ['Instructions', 16384]] as $key => [$label, $max]) {
            check_text($errors, $key, $label, $max);
        }
        if (!in_array(posted('class'), array_column($me['classes'], 'id'), true)) { $errors['class'] = 'Choose one of your classes.'; }
        $deadline = posted('deadline');
        $utc = preg_match('/\A\d{4}-\d{2}-\d{2}T\d{2}:\d{2}\z/', $deadline) ? $deadline . ':00Z' : $deadline;
        if (!valid_timestamp($utc) || $utc <= $me['now']) { $errors['deadline'] = 'Enter a deadline after ' . when($me['now']) . '.'; }
        save_or_error(fn() => $api->setAssignment([
            'class' => posted('class'), 'title' => posted('title'),
            'instructions' => posted('instructions'), 'deadline' => $utc,
        ]), '/assignments', $errors);
    }
    errors($errors);
    echo '<p class="eyebrow">FOR YOUR CLASS</p>'
        . '<h1>New assignment</h1>'
        . '<p class="lead">Give your pupils a clear place to start.</p>';
    if ($old !== null) {
        echo '<p class="notice">The class, title and instructions are filled in for you. Change what you like and enter a new deadline.</p>';
    }
    echo '<div class="panel form-panel">';
    form_start('/new-assignment');
    choices('class', 'Class', array_column($me['classes'], 'name', 'id'), $errors, $old['class'] ?? '');
    field('title', 'Title', $errors, 'text', 512, '', $old['title'] ?? '');
    field('instructions', 'Instructions', $errors, 'textarea', 16384, '', $old['instructions'] ?? '');
    field('deadline', 'Deadline', $errors, 'datetime-local', 20, 'Use UTC. School time: ' . when($me['now']) . '.');
    echo '<button type="submit">Set assignment</button>'
        . '</form>'
        . '</div>';
    return 'New assignment';
};
return ['menu' => 'New assignment', 'roles' => ['teacher'], 'order' => 30, 'handler' => $handler];
