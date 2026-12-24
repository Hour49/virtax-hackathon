<?php
declare(strict_types=1);
$requireLibrary('message-view');

$handler = static function (DataApi $api, array $me): string
{
    $messages = $api->messages();
    $errors = [];
    if ($_SERVER['REQUEST_METHOD'] === 'POST') {
        if ($me['person']['role'] === 'parent') { throw new DataFailure(true, true); }
        if ($me['person']['role'] !== 'pupil' && isset($_POST['teacher_only'])) { throw new DataFailure(true, true); }
        check_text($errors, 'text', 'Message', 8192);
        $contact = current(array_filter($me['contacts'], fn(array $c): bool => $c['person']['id'] === posted('to')));
        if (!$contact) { $errors['to'] = 'Choose a recipient from the list.'; }
        if (!$contact || !in_array(posted('about_pupil'), $contact['pupils'], true)) {
            $errors['about_pupil'] = 'Choose a pupil linked to this recipient.';
        }
        if (array_key_exists('teacher_only', $_POST) && $_POST['teacher_only'] !== '1') {
            $errors['teacher_only'] = 'Choose whether this message is only for the teacher.';
        }
        $body = ['to' => posted('to'), 'about_pupil' => posted('about_pupil'),
            'text' => posted('text'), 'teacher_only' => posted('teacher_only') === '1'];
        save_or_error(fn() => $api->sendMessage($body), '/messages', $errors);
    }
    errors($errors);
    $names = people($me);
    ?>
    <p class="eyebrow">KEEP IN TOUCH</p>
    <h1>Messages</h1>
    <p class="lead">Questions, encouragement and the little things that help.</p>
    <?php if ($me['person']['role'] === 'parent'): ?>
        <p class="notice">
            You can read your conversations and your child’s shared messages. Parents cannot send messages here.
        </p>
    <?php elseif ($me['person']['role'] === 'pupil'): ?>
        <p class="notice">
            Your parents can read messages you send to your teachers unless you mark them “Only for the teacher”.
        </p>
    <?php endif; ?>
    <?php if (!$messages): ?>
        <p class="empty">No messages yet.</p>
    <?php endif; ?>
    <ol class="cards messages">
        <?php foreach ($messages as $message) { render_message($message, $names); } ?>
    </ol>
    <?php if ($me['contacts']) { render_message_form($me, $errors, $names); }
    return 'Messages';
};
return ['menu' => 'Messages', 'roles' => ['pupil', 'teacher', 'parent'], 'order' => 40, 'handler' => $handler];
