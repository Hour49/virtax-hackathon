<?php
declare(strict_types=1);

// Numbered or bulleted lines are steps. Without them, every sentence is one.
$splitSteps = static function (string $text): array
{
    if (preg_match('/(?:\A|[.!?:]\s|\n)\s*1[.)]\s.*\s2[.)]\s/su', $text)) {
        $text = preg_replace('/(?<=[.!?;:])[ \t]+(?=\d{1,2}[.)]\s)/u', "\n", $text);
    }
    $lines = array_filter(array_map('trim', preg_split('/\R/u', $text)), fn(string $line): bool => $line !== '');
    $marker = '/\A(?:(?:step\s+)?\d{1,3}[.):]|[-*•–])\s+(?=\S)/iu';
    $marked = [];
    $sentences = [];
    foreach ($lines as $line) {
        $plain = preg_replace($marker, '', $line);
        if ($plain !== $line) {
            $marked[] = $plain;
        } elseif ($marked) {
            $marked[count($marked) - 1] .= ' ' . $line;
        }
        $parts = preg_split('/(?<=[.!?]|[.!?]["”’)])(?<!\bp\.|\bpp\.|\bMr\.|\bMrs\.|\bMs\.|\bDr\.|\bfig\.|\bFig\.|e\.g\.|i\.e\.)\s+(?=[^\s\p{Ll}])/u', $plain);
        foreach ($parts as $part) {
            if (trim($part) !== '') { $sentences[] = trim($part); }
        }
    }
    return count($marked) > 1 ? $marked : $sentences;
};

$handler = static function (DataApi $api, array $me) use ($splitSteps): string
{
    $id = query_id('id');
    $assignment = current(array_filter($api->assignments(), fn(array $a): bool => $a['id'] === $id));
    if (!$assignment) {
        throw new PageError('This assignment is not available. Open Assignments to find your work.', 404);
    }
    $submissions = $api->submissions(['assignment' => $id]);
    $errors = [];
    $family = '447312a2c09c0c7f487bebcafb056f03';
    $steps = $me['person']['role'] === 'pupil' ? $splitSteps($assignment['instructions']) : [];
    // One single step is nothing to split.
    if (count($steps) < 2) { $steps = []; }
    $sentDone = null;
    if ($_SERVER['REQUEST_METHOD'] === 'POST') {
        if ($me['person']['role'] !== 'pupil') { throw new DataFailure(true, true); }
        if (posted('form') === 'steps') {
            if (!$steps) {
                throw new PageError('This assignment has no steps to tick. Open Assignments to find your work.', 404);
            }
            $sentDone = [];
            foreach (array_keys($steps) as $index) {
                if (posted('done-' . ($index + 1)) !== '') { $sentDone[] = $index + 1; }
            }
            save_or_error(fn() => $api->saveExtra($family, 'assignment-' . $id, ['done' => $sentDone]), '/assignment?id=' . $id, $errors);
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
    if ($steps) {
        $done = $sentDone;
        if ($done === null) {
            $saved = $api->extra($family, 'assignment-' . $id);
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
                . '<p class="prose" id="step-' . h($number) . '">' . h($step) . '</p>'
                . '<label class="tick" for="done-' . h($number) . '">'
                . '<input type="checkbox" id="done-' . h($number) . '" name="done-' . h($number) . '" value="1"'
                . ' aria-describedby="step-' . h($number) . '"'
                . (in_array($number, $done, true) ? ' checked' : '') . '>Done</label>'
                . '</li>';
        }
        echo '</ol>'
            . '<button type="submit">Save steps</button>'
            . '</form>'
            . '</section>';
    }
    if ($me['person']['role'] === 'teacher') {
        echo '<p>'
            . '<a class="button" href="/submissions?assignment=' . h($id) . '">View hand-ins</a>'
            . '</p>';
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
