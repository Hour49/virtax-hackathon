<?php
declare(strict_types=1);

$handler = static function (DataApi $api, array $me): string
{
    if ($_SERVER['REQUEST_METHOD'] !== 'GET') {
        throw new PageError('Open this page using a link.', 405);
    }
    // The school week runs from Monday 00:00 up to, but not including, the next Monday 00:00 (UTC).
    $now = new DateTimeImmutable($me['now']);
    $monday = $now->setTime(0, 0)->modify('-' . ((int) $now->format('N') - 1) . ' days');
    $start = $monday->format('Y-m-d\TH:i:s\Z');
    $end = $monday->modify('+7 days')->format('Y-m-d\TH:i:s\Z');

    $assignments = array_values(array_filter($api->assignments(),
        fn(array $a): bool => $a['deadline'] >= $start && $a['deadline'] < $end));
    usort($assignments, fn(array $a, array $b): int => [$a['deadline'], $a['id']] <=> [$b['deadline'], $b['id']]);
    $messages = array_values(array_filter($api->messages(),
        fn(array $m): bool => $m['sent_at'] >= $start && $m['sent_at'] < $end));
    $submissions = $api->submissions();
    $names = people($me);
    $childIds = array_column($me['children'], 'id');

    echo '<p class="eyebrow">YOUR CHILDREN’S SCHOOL WEEK</p>'
        . '<h1>This week</h1>'
        . '<p class="lead">' . h($monday->format('l j M Y')) . ' to ' . h($monday->modify('+6 days')->format('l j M Y')) . '</p>';

    echo '<section class="section">'
        . '<h2>Schoolwork to hand in</h2>';
    if (!$assignments) {
        echo '<p class="empty">No schoolwork has its deadline in these days.</p>';
    } else {
        echo '<ul class="cards assignment-list">';
        foreach ($assignments as $assignment) {
            echo '<li class="panel" id="assignment-' . h($assignment['id']) . '">'
                . '<div class="record-meta">'
                . '<span>Class ' . h(class_name($me, $assignment['class'])) . '</span>' . "\n"
                . '<span>Deadline: ' . h(when($assignment['deadline'])) . '</span>'
                . '</div>'
                . '<h3>'
                . '<a href="/assignment?id=' . h($assignment['id']) . '">' . h($assignment['title']) . '</a>'
                . '</h3>';
            foreach ($me['classes'] as $class) {
                if ($class['id'] !== $assignment['class']) { continue; }
                foreach ($class['pupils'] as $pupil) {
                    if (!in_array($pupil['id'], $childIds, true)) { continue; }
                    $work = current(array_filter($submissions,
                        fn(array $s): bool => $s['assignment'] === $assignment['id'] && $s['pupil'] === $pupil['id'])) ?: null;
                    echo '<p><strong>' . h($pupil['name']) . '</strong> ';
                    badge(work_status($assignment, $work, $me['now']));
                    if ($work) {
                        echo ' <span class="muted">' . h(when($work['submitted_at'])) . '</span>';
                    }
                    echo '</p>';
                }
            }
            echo '</li>';
        }
        echo '</ul>';
    }
    echo '</section>';

    echo '<section class="section">'
        . '<h2>Messages</h2>';
    if (!$messages) {
        echo '<p class="empty">No messages were sent in these days.</p>';
    } else {
        echo '<ol class="cards messages">';
        foreach ($messages as $message) {
            echo '<li class="panel" id="message-' . h($message['id']) . '">'
                . '<div class="record-meta">'
                . '<strong>' . h($names[$message['from']] ?? 'Parent') . ' '
                . '<span aria-hidden="true">→</span> ' . h($names[$message['to']] ?? 'Parent')
                . '</strong>'
                . '<span>' . h(when($message['sent_at'])) . '</span>'
                . '</div>'
                . '<p class="prose">' . h($message['text']) . '</p>'
                . '<p class="muted">About ' . h($names[$message['about_pupil']] ?? 'your child') . '</p>'
                . '</li>';
        }
        echo '</ol>';
    }
    echo '</section>';
    return 'This week';
};
return ['menu' => 'This week', 'roles' => ['parent'], 'order' => 5, 'handler' => $handler];
