<?php
declare(strict_types=1);

$handler = static function (DataApi $api, array $me): string
{
    $errors = [];
    $sameDay = [];
    $choice = '';
    if ($_SERVER['REQUEST_METHOD'] === 'POST') {
        foreach (['title' => ['Title', 512], 'instructions' => ['Instructions', 16384]] as $key => [$label, $max]) {
            check_text($errors, $key, $label, $max);
        }
        if (!in_array(posted('class'), array_column($me['classes'], 'id'), true)) { $errors['class'] = 'Choose one of your classes.'; }
        $deadline = posted('deadline');
        $utc = preg_match('/\A\d{4}-\d{2}-\d{2}T\d{2}:\d{2}\z/', $deadline) ? $deadline . ':00Z' : $deadline;
        if (!valid_timestamp($utc) || $utc <= $me['now']) { $errors['deadline'] = 'Enter a deadline after ' . when($me['now']) . '.'; }
        if (!$errors) {
            $day = substr($utc, 0, 10);
            $sameDay = array_filter($api->assignments(['class' => posted('class')]),
                fn(array $a): bool => $a['class'] === posted('class') && substr($a['deadline'], 0, 10) === $day);
            // The confirmation counts only for the class and day that the warning was about.
            $choice = posted('class') . ' ' . $day;
        }
        if (!$sameDay || posted('anyway') === $choice) {
            save_or_error(fn() => $api->setAssignment([
                'class' => posted('class'), 'title' => posted('title'),
                'instructions' => posted('instructions'), 'deadline' => $utc,
            ]), '/assignments', $errors);
        }
    }
    errors($errors);
    if ($sameDay) {
        echo '<section class="notice section" id="same-day" tabindex="-1" autofocus aria-labelledby="same-day-title">'
            . '<h2 id="same-day-title">Same-day deadline</h2>'
            . '<p>Your new assignment is not set yet. Class ' . h(class_name($me, posted('class')))
            . ' already has a deadline on ' . h((new DateTimeImmutable($utc))->format('j M Y')) . ':</p>'
            . '<ul>';
        foreach ($sameDay as $other) {
            echo '<li>'
                . '<a href="/assignment?id=' . h($other['id']) . '">' . h($other['title']) . '</a>'
                . '<br><span class="muted">Deadline: ' . h(when($other['deadline'])) . '</span>'
                . '</li>';
        }
        echo '</ul>'
            . '<p>Choose another deadline below, or confirm at the end of the form that you want to keep this one.</p>'
            . '</section>';
    }
    echo '<p class="eyebrow">FOR YOUR CLASS</p>'
        . '<h1>New assignment</h1>'
        . '<p class="lead">Give your pupils a clear place to start.</p>'
        . '<div class="panel form-panel">';
    form_start('/new-assignment');
    choices('class', 'Class', array_column($me['classes'], 'name', 'id'), $errors);
    field('title', 'Title', $errors);
    field('instructions', 'Instructions', $errors, 'textarea', 16384);
    field('deadline', 'Deadline', $errors, 'datetime-local', 20, 'Use UTC. School time: ' . when($me['now']) . '.');
    echo '<button type="submit">Set assignment</button>';
    if ($sameDay) {
        echo ' <button type="submit" name="anyway" value="' . h($choice) . '">Set assignment anyway</button>';
    }
    echo '</form>'
        . '</div>';
    return 'New assignment';
};
return ['menu' => 'New assignment', 'roles' => ['teacher'], 'order' => 30, 'handler' => $handler];
