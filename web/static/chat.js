/* Progressive enhancement: the ordinary HTML form remains usable without JS. */
(() => {
  const form = document.querySelector('form[data-chat]');
  const thread = document.getElementById('chat-thread');
  if (!form || !thread || !window.fetch || !window.DOMParser) return;
  form.classList.add('js-chat');
  const input = form.elements.q;
  const button = form.querySelector('button[type=submit], button:not([type])');
  const hint = document.getElementById('chat-key-hint');
  if (hint) hint.textContent = 'Enter to send · Shift+Enter for a new line';
  function resize() {
    input.style.height = 'auto';
    input.style.height = Math.min(input.scrollHeight, 216) + 'px';
    input.style.overflowY = input.scrollHeight > 216 ? 'auto' : 'hidden';
  }
  input.addEventListener('input', resize);
  input.addEventListener('keydown', event => {
    if (event.key === 'Enter' && !event.shiftKey && !event.isComposing && !event.repeat) {
      event.preventDefault();
      if (!busy) form.requestSubmit();
    }
  });
  resize();
  let busy = false;
  let lastSent = 0;
  const setStatus = text => document.querySelectorAll('[data-chat-status]').forEach(node => { node.textContent = text; });
  const pause = ms => new Promise(resolve => setTimeout(resolve, ms));

  function bubble(label, text, kind) {
    const article = document.createElement('article');
    article.className = 'chat-message chat-' + kind;
    const title = document.createElement('strong');
    title.textContent = label;
    const body = document.createElement('p');
    body.textContent = text;
    article.append(title, body);
    return article;
  }

  form.addEventListener('submit', async event => {
    event.preventDefault();
    if (busy || !form.reportValidity()) return;
    const question = input.value.trim();
    if (!question) { input.focus(); return; }
    if (new TextEncoder().encode(question).length > 4000) {
      input.setCustomValidity('Enter a question of at most 4,000 bytes.');
      input.reportValidity();
      input.setCustomValidity('');
      return;
    }
    const data = new URLSearchParams(new FormData(form));
    data.set('q', question);
    busy = true;
    button.disabled = true;
    const buttonText = button.textContent;
    button.textContent = 'Sending…';
    setStatus('Sending…');
    if (thread.dataset.empty === 'true') { thread.replaceChildren(); thread.dataset.empty = 'false'; }
    thread.append(bubble('You', question, 'user'));
    const pending = bubble('StackPower Agent', 'Preparing your request…', 'pending');
    pending.setAttribute('role', 'status');
    pending.querySelector('p').classList.add('chat-pulse');
    thread.append(pending);
    input.value = '';
    resize();
    form.setAttribute('aria-busy', 'true');
    try {
      const wait = Math.max(0, 2200 - (Date.now() - lastSent));
      if (wait) { pending.querySelector('p').textContent = 'Waiting briefly before sending…'; await pause(wait); }
      pending.querySelector('p').textContent = 'Sending your message…';
      lastSent = Date.now();
      const timer = setTimeout(() => { pending.querySelector('p').textContent = 'Waiting for a response…'; setStatus('Waiting for response'); }, 600);
      let response;
      try {
        response = await fetch(form.action, {method:'POST', body:data, headers:{'Content-Type':'application/x-www-form-urlencoded;charset=UTF-8'}, credentials:'same-origin'});
      } finally { clearTimeout(timer); }
      const page = new DOMParser().parseFromString(await response.text(), 'text/html');
      if (!response.ok) {
        const message = page.querySelector('#main-content p');
        throw new Error(message ? message.textContent : 'The server could not process this request.');
      }
      const result = page.getElementById('chat-thread');
      let responseFailed = false;
      if (result && result.lastElementChild) {
        const reply = document.importNode(result.lastElementChild, true);
        reply.classList.add('chat-arrival');
        responseFailed = !!reply.querySelector("a[href='/settings#provider-help']");
        if (responseFailed && !input.value) { input.value = question; resize(); }
        pending.replaceWith(reply);
      } else {
        // Gmail and email-compose requests return their existing review page instead of a chat answer.
        const main = page.getElementById('main-content');
        if (!main) throw new Error('The server returned an unexpected response.');
        main.querySelectorAll('script, footer').forEach(node => node.remove());
        const section = document.createElement('div');
        section.className = 'chat-tool-result';
        while (main.firstChild) section.append(main.firstChild);
        pending.replaceWith(section);
      }
      setStatus(responseFailed ? 'Request failed' : 'Response shown');
    } catch (error) {
      setStatus('Request not completed');
      pending.replaceWith(bubble('Message not completed', error.message || 'Could not reach the server. Check your connection and try again.', 'error'));
      if (!input.value) { input.value = question; resize(); }
    } finally {
      form.removeAttribute('aria-busy');
      button.disabled = false;
      button.textContent = buttonText;
      busy = false;
      if (document.activeElement === document.body) input.focus({preventScroll:true});
    }
  });
})();
