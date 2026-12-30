<?php
declare(strict_types=1);

$handler = static function (DataApi $api, array $me): string
{
    $messages = $api->messages();
    $errors = [];
    if ($_SERVER['REQUEST_METHOD'] === 'POST') {
        if ($me['person']['role'] === 'parent') {
            if (posted('message') === '') { throw new DataFailure(true, true); }
            $dealtWith = (int) posted('message');
            if (!in_array($dealtWith, array_column($messages, 'id'), true)) {
                throw new PageError('This message is not available. Open Messages again.', 404);
            }
            save_or_error(fn() => $api->saveExtra('f2f3c4cd58a1692528b3e4136d9b7546', 'message-' . $dealtWith, ['put_away' => true]), '/messages', $errors);
        } else {
            check_text($errors, 'text', 'Message', 8192);
            $contact = current(array_filter($me['contacts'], fn(array $c): bool => $c['person']['id'] === posted('to')));
            if (!$contact) { $errors['to'] = 'Choose a recipient from the list.'; }
            if (!$contact || !in_array(posted('about_pupil'), $contact['pupils'], true)) { $errors['about_pupil'] = 'Choose a pupil linked to this recipient.'; }
            save_or_error(fn() => $api->sendMessage([
                'to' => posted('to'), 'about_pupil' => posted('about_pupil'), 'text' => posted('text'),
            ]), '/messages', $errors);
        }
    }
    errors($errors);
    $any = (bool) $messages;
    if ($me['person']['role'] === 'parent') {
        $messages = array_filter($messages, fn(array $m): bool => !is_put_away($api, $m));
    }
    $names = people($me);
    echo '<p class="eyebrow">KEEP IN TOUCH</p>'
        . '<h1>Messages</h1>'
        . '<p class="lead">Questions, encouragement and the little things that help.</p>';
    if ($me['person']['role'] === 'parent') {
        echo '<p class="notice">You can read your conversations and your child’s messages. Parents cannot send messages here.</p>';
    }
    if (!$messages) { echo '<p class="empty">' . ($any ? 'You have dealt with all your messages.' : 'No messages yet.') . '</p>'; }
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
            . '<p class="muted">About ' . h($names[$message['about_pupil']]) . '</p>';
        if ($me['person']['role'] === 'parent') {
            form_start('/messages');
            echo '<input type="hidden" name="message" value="' . h($message['id']) . '">'
                . '<button type="submit">Put away</button>'
                . '</form>';
        }
        echo '</li>';
    }
    echo '</ol>';
    if ($me['contacts']) {
        echo '<section class="panel section">'
            . '<h2>New message</h2>';
        if ($me['person']['role'] === 'pupil') { echo '<p class="notice" id="message-privacy">Your parents can read messages you send to your teachers.</p>'; }
        form_start('/messages');
        choices('to', 'Recipient', array_column(array_column($me['contacts'], 'person'), 'name', 'id'), $errors);
        $pupils = [];
        foreach ($me['contacts'] as $contact) {
            foreach ($contact['pupils'] as $id) { $pupils[$id] = $names[$id]; }
        }
        choices('about_pupil', 'Pupil', $pupils, $errors);
        field('text', 'Message', $errors, 'textarea', 8192);
        echo '<button type="submit">Send message</button>'
            . '</form>'
            . '</section>';
    }
    return 'Messages';
};
return ['menu' => 'Messages', 'roles' => ['pupil', 'teacher', 'parent'], 'order' => 40, 'handler' => $handler];
