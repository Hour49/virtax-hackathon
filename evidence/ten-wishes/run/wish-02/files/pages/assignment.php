<?php
declare(strict_types=1);

// Splits instructions into steps. Returns an empty list when the task is too short to need them.
$splitSteps = static function (string $text): array
{
    $lines = array_values(array_filter(array_map('trim', preg_split('/\R/u', $text)), fn(string $line): bool => $line !== ''));
    $steps = [];
    // Numbered lines come first, then bullets. A line without a mark continues the step above it.
    foreach (['/\A(?:step\s+)?\d{1,3}\s*[.):](?:\s+|(?=\p{L}))(.+)\z/iu', '/\A[-*•–]\s+(.+)\z/u'] as $marker) {
        $marked = [];
        foreach ($lines as $line) {
            if (preg_match($marker, $line, $match)) {
                $marked[] = $match[1];
            } elseif ($marked) {
                $marked[count($marked) - 1] .= "\n" . $line;
            }
        }
        if (count($marked) >= 2) {
            $steps = $marked;
            break;
        }
    }
    if (!$steps) {
        foreach ($lines as $line) {
            foreach (preg_split('/(?<=[.!?])\s+(?=[\p{Lu}\d"“‘(])/u', $line) as $sentence) {
                $sentence = trim(preg_replace('/\A\d{1,3}[.)](?:\s+|\z)/u', '', $sentence));
                if ($sentence !== '') { $steps[] = $sentence; }
            }
        }
        if (count($steps) < 2 || (count($steps) === 2 && strlen($text) <= 200)) { return []; }
    }
    // The numbers of all ticked steps have to fit into one small record.
    if (count($steps) > 900) {
        $steps = array_merge(array_slice($steps, 0, 899), [implode("\n", array_slice($steps, 899))]);
    }
    return $steps;
};

$handler = static function (DataApi $api, array $me) use ($splitSteps): string
{
    $id = query_id('id');
    $assignment = current(array_filter($api->assignments(), fn(array $a): bool => $a['id'] === $id));
    if (!$assignment) {
        throw new PageError('This assignment is not available. Open Assignments to find your work.', 404);
    }
    $submissions = $api->submissions(['assignment' => $id]);
    $steps = $me['person']['role'] === 'pupil' ? $splitSteps($assignment['instructions']) : [];
    $done = null;
    $errors = [];
    if ($_SERVER['REQUEST_METHOD'] === 'POST') {
        if ($me['person']['role'] !== 'pupil') { throw new DataFailure(true, true); }
        if (posted('form') === 'steps') {
            if (!$steps) { throw new PageError('This assignment has no steps. Open it again.', 404); }
            $done = [];
            foreach (array_keys($steps) as $index) {
                if (posted('step-' . ($index + 1)) === '1') { $done[] = $index + 1; }
            }
            save_or_error(fn() => $api->saveExtra('k4m9', 'assignment-' . $id, ['done' => $done]), '/assignment?id=' . $id, $errors);
        } else {
            check_text($errors, 'work', 'Work', 16384);
            save_or_error(fn() => $api->handIn(['assignment' => $id, 'work' => posted('work')]), '/assignment?id=' . $id, $errors);
        }
    }
    errors($errors);
    echo '<a class="back" href="/assignments">← Back to assignments</a>'
        . '<article id="assignment-' . h($id) . '">'
        . '<p class="eyebrow">CLASS ' . h(class_name($me, $assignment['class'])) . '</p>'
        . '<h1>' . h($assignment['title']) . '</h1>'
        . '<p class="deadline">Deadline: '
        . '<strong>' . h(when($assignment['deadline'])) . '</strong>'
        . '</p>'
        . '<section class="panel section">'
        . '<h2>Instructions</h2>'
        . '<p class="prose">' . h($assignment['instructions']) . '</p>'
        . '</section>'
        . '</article>';
    if ($me['person']['role'] === 'teacher') {
        echo '<p>'
            . '<a class="button" href="/submissions?assignment=' . h($id) . '">View hand-ins</a>'
            . '</p>';
    }
    if ($steps) {
        if ($done === null) {
            $saved = $api->extra('k4m9', 'assignment-' . $id);
            $done = $saved['value']['done'] ?? [];
            if (!is_array($done)) { $done = []; }
        }
        echo '<section class="panel section">'
            . '<h2>Steps</h2>';
        form_start('/assignment?id=' . $id);
        echo '<input type="hidden" name="form" value="steps">'
            . '<ol class="steps">';
        foreach ($steps as $index => $step) {
            $number = $index + 1;
            echo '<li>'
                . '<p class="prose" id="step-text-' . h($number) . '">' . h($step) . '</p>'
                . '<label class="tick"><input type="checkbox" name="step-' . h($number) . '" value="1"'
                . ' aria-describedby="step-text-' . h($number) . '"'
                . (in_array($number, $done, true) ? ' checked' : '') . '>Done</label>'
                . '</li>';
        }
        echo '</ol>'
            . '<button type="submit">Save steps</button>'
            . '</form>'
            . '</section>';
    }
    $names = people($me);
    if ($me['person']['role'] === 'parent') {
        $class = current(array_filter($me['classes'], fn(array $c): bool => $c['id'] === $assignment['class']));
        foreach ($class['pupils'] as $child) {
            if (!in_array($child['id'], array_column($me['children'], 'id'), true)) { continue; }
            $work = current(array_filter($submissions, fn(array $s): bool => $s['pupil'] === $child['id'])) ?: null;
            echo '<section class="panel section" id="person-' . h($child['id']) . '">';
            echo '<h2>Work from ' . h($child['name']) . '</h2>';
            badge(work_status($assignment, $work, $me['now']));
            if ($work) {
                echo '<div id="submission-' . h($work['id']) . '">';
                echo '<p class="muted">' . h(when($work['submitted_at'])) . '</p>';
                echo '<p class="prose">' . h($work['work']) . '</p>';
                echo '</div>';
            }
            echo '</section>';
        }
    } else {
        foreach ($submissions as $submission) {
            echo '<section class="panel section" id="submission-' . h($submission['id']) . '">'
                . '<h2>Work from ' . h($names[$submission['pupil']]) . '</h2>';
            badge(work_status($assignment, $submission, $me['now']));
            echo '<p class="muted">' . h(when($submission['submitted_at'])) . '</p>'
                . '<p class="prose">' . h($submission['work']) . '</p>'
                . '</section>';
        }
    }
    if ($me['person']['role'] === 'pupil' && !$submissions) {
        echo '<section class="panel section">'
            . '<h2>Hand in work</h2>'
            . '<p>Write your answer below. Once handed in, it cannot be changed.</p>';
        if ($assignment['deadline'] < $me['now']) { echo '<p class="notice">The deadline has passed. You can still hand in your work.</p>'; }
        form_start('/assignment?id=' . $id);
        field('work', 'Work', $errors, 'textarea', 16384);
        echo '<button type="submit">Hand in</button>'
            . '</form>'
            . '</section>';
    }
    return $assignment['title'];
};
return ['menu' => null, 'roles' => ['pupil', 'teacher', 'parent'], 'order' => 15, 'handler' => $handler];
