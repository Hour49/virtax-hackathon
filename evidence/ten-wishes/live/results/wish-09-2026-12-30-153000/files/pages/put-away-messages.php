<?php
declare(strict_types=1);

$handler = static function (DataApi $api, array $me): string
{
    if ($_SERVER['REQUEST_METHOD'] !== 'GET') {
        throw new PageError('Open this page using a link.', 405);
    }
    $messages = array_filter($api->messages(), fn(array $m): bool => is_put_away($api, $m));
    $names = people($me);
    echo '<p class="eyebrow">KEEP IN TOUCH</p>'
        . '<h1>Put away messages</h1>'
        . '<p class="lead">The messages you have dealt with.</p>';
    if (!$messages) {
        echo '<p class="empty">Nothing here yet.</p>';
        return 'Put away messages';
    }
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
            . '<p class="muted">About ' . h($names[$message['about_pupil']]) . '</p>'
            . '</li>';
    }
    echo '</ol>';
    return 'Put away messages';
};
return ['menu' => 'Put away messages', 'roles' => ['parent'], 'order' => 45, 'handler' => $handler];
