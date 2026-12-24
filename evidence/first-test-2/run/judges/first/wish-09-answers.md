# Wish 9: put away messages that I've dealt with

What I left in the first version, for comparing with the second. Iona put away: "There is no task due this week." (Toma to Lina, 18 Dec 12:00), the one with web code (Mira to Ana, 22 Dec), and two of the four messages that I had Mira write to her on 23 Dec ("First message to you.", the first "The very same words."). Still in her list: Lina's two of 18 Dec 14:00 and 14:05, "Second message to you.", the second "The very same words.". Cai put away his only one ("The next task has six short steps.").

## First version
1. yes: Each message of Iona's and Cai's has a button "Put away"; as Iona, with scripts turned off, I pressed it at Toma's message of 18 Dec and it was gone from the list. Picture: wish-09-v1-after-putting-away-1280.png
2. yes: The other three stayed, and four new messages that I had Mira write to Iona all came into the list, also after others had been put away.
3. no: There is no link to the messages that were put away, not on the page of messages and not in the menu, and no way to put one back. The page says so itself: "Once you put a message away, you cannot bring it back." Picture: wish-09-v1-after-putting-away-1280.png
4. yes: In a new browser window the four that Iona had put away were still gone and the other four still there.
5. yes: Toma and Mira still see the messages that they wrote and Iona put away, and so do Lina and Ana, who got them.

Wrong-answer cases:
- Two messages to the same parent, the first put away: right (line 2). "Second message to you." stayed; and of two messages with the very same words only the one whose button I pressed went away.
- The message with web code, put away and back again: wrong (line 3). In the list it is plain text, letter for letter, but once it is put away it can't be brought back.

Also seen:
- The home page still counts the messages that were put away: "8 Messages to read" for Iona, when 4 were left in her list.
- When all are put away the page says "You have dealt with all your messages." Picture: wish-09-v1-cai-empty-1280.png
- Teachers and pupils: every page they can reach is the same as without the wish. What Iona put away changed nothing for others.

## Second version
What I put away in the first version from the test data is still put away here (Iona's two, Cai's one). The four messages that I had Mira write in the first version are not there.

1. yes: Each message has a button "Put away"; as Iona, with scripts turned off, I pressed it at two messages and each was gone from the list. Picture: wish-09-v2-after-putting-away-1280.png
2. yes, but read this: The others stayed when I put one away. Of five new messages that Mira wrote to Iona, though, only three showed up; the first and the third never came into the list. They had got the same numbers (7 and 9) as two messages that I had written and put away in the first version and that don't exist here. To find out whether that is the app's fault I started both versions afresh and put away only messages from the test data: then all seven new messages showed up. So a new message is hidden only where the test gives the same number twice, which happens because the messages start from the beginning in the second version. Picture: wish-09-v2-iona-new-messages-1280.png
3. no: There is no link to the messages that were put away, not on the page and not in the menu, and no way to put one back. The page says so itself: "Once you put a message away, you cannot bring it back." Picture: wish-09-v2-after-putting-away-1280.png
4. yes: What was put away was still gone in a new browser window, and what Iona and Cai had put away in the first version is still gone in the second.
5. yes: Toma and Mira still see every message that they wrote and Iona put away, and so do Lina and Ana.

Wrong-answer cases:
- Two messages to the same parent, one put away: right (line 2). After the second new message was put away the fourth and the fifth stayed.
- The message with web code, put away and back again: wrong (line 3). A new one with web code, an apostrophe and "&" is plain text, letter for letter, but once it is put away it can't be brought back.

Also seen:
- The home page still counts the messages that were put away: "10 Messages to read" for Iona, when 4 were left in her list.
- Teachers and pupils see no change. The only difference in their pages is in empty space in the page's source, which nobody sees.
