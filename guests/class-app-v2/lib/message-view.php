<?php
declare(strict_types=1);

function render_message(array $message, array $names): void
{
    ?>
    <li class="panel" id="message-<?= h($message['id']) ?>">
        <div class="record-meta">
            <strong>
                <?= h($names[$message['from']] ?? 'Parent') ?>
                <span aria-hidden="true">→</span>
                <?= h($names[$message['to']] ?? 'Parent') ?>
            </strong>
            <span><?= h(when($message['sent_at'])) ?></span>
        </div>
        <?php if ($message['teacher_only']): ?>
            <p class="privacy-label">Only for the teacher</p>
        <?php endif; ?>
        <p class="prose"><?= h($message['text']) ?></p>
        <p class="muted">About <?= h($names[$message['about_pupil']]) ?></p>
    </li>
    <?php
}

function render_message_form(array $me, array $errors, array $names): void
{
    $pupils = [];
    foreach ($me['contacts'] as $contact) {
        foreach ($contact['pupils'] as $id) { $pupils[$id] = $names[$id]; }
    }
    ?>
    <section class="panel section">
        <h2>New message</h2>
        <?php form_start('/messages'); ?>
            <?php choices('to', 'Recipient', array_column(array_column($me['contacts'], 'person'), 'name', 'id'), $errors); ?>
            <?php choices('about_pupil', 'Pupil', $pupils, $errors); ?>
            <?php field('text', 'Message', $errors, 'textarea', 8192); ?>
            <?php if ($me['person']['role'] === 'pupil'): ?>
                <div class="field privacy-choice">
                    <?php field_error('teacher_only', $errors); ?>
                    <input type="checkbox" id="teacher_only" name="teacher_only" value="1"
                        <?= posted('teacher_only') === '1' ? 'checked' : '' ?>
                        <?= isset($errors['teacher_only']) ? 'aria-invalid="true"' : '' ?>
                        aria-describedby="message-privacy<?= isset($errors['teacher_only']) ? ' teacher_only-error' : '' ?>">
                    <label for="teacher_only">Only for the teacher</label>
                    <p class="hint" id="message-privacy">
                        Only you and the receiving teacher can read it. Leave this unchecked to let your parents read it too.
                    </p>
                </div>
            <?php endif; ?>
            <button type="submit">Send message</button>
        </form>
    </section>
    <?php
}
