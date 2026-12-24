<?php
declare(strict_types=1);

$handler = static function (DataApi $api, array $me): string
{
    $messages = $api->messages();
    $errors = [];
    $parent = $me['person']['role'] === 'parent';
    if ($_SERVER['REQUEST_METHOD'] === 'POST' && $parent) {
        $done = posted('message');
        if (!in_array($done, array_map('strval', array_column($messages, 'id')), true)) { throw new DataFailure(true, true); }
        save_or_error(fn() => $api->saveExtra('k4m9', 'message-' . $done, ['put_away' => true]), '/messages', $errors);
    } elseif ($_SERVER['REQUEST_METHOD'] === 'POST') {
        check_text($errors, 'text', 'Message', 8192);
        $contact = current(array_filter($me['contacts'], fn(array $c): bool => $c['person']['id'] === posted('to')));
        if (!$contact) { $errors['to'] = 'Choose a recipient from the list.'; }
        if (!$contact || !in_array(posted('about_pupil'), $contact['pupils'], true)) { $errors['about_pupil'] = 'Choose a pupil linked to this recipient.'; }
        save_or_error(fn() => $api->sendMessage([
            'to' => posted('to'), 'about_pupil' => posted('about_pupil'), 'text' => posted('text'),
        ]), '/messages', $errors);
    }
    errors($errors);
    $names = people($me);
    echo '<p class="eyebrow">KEEP IN TOUCH</p>'
        . '<h1>Messages</h1>'
        . '<p class="lead">Questions, encouragement and the little things that help.</p>';
    if ($me['person']['role'] === 'parent') {
        echo '<p class="notice">You can read your conversations and your child’s messages. Parents cannot send messages here.</p>';
    }
    if ($parent) {
        echo '<section class="section">'
            . '<h2>Still to deal with</h2>';
        $received = count($messages);
        $messages = array_filter($messages, static function (array $m) use ($api): bool {
            $saved = $api->extra('k4m9', 'message-' . $m['id']);
            return ($saved['value']['put_away'] ?? false) !== true;
        });
        if ($received && !$messages) { echo '<p class="empty">You have put away all your messages.</p>'; }
        if (!$received) { echo '<p class="empty">No messages yet.</p>'; }
    } elseif (!$messages) { echo '<p class="empty">No messages yet.</p>'; }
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
        if ($parent) {
            form_start('/messages');
            echo '<input type="hidden" name="message" value="' . h($message['id']) . '">'
                . '<button type="submit">Put away</button>'
                . '</form>';
        }
        echo '</li>';
    }
    echo '</ol>';
    if ($parent) { echo '</section>'; }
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
