// Fetchr Web Extension Background Service Worker
// Automatically intercepts web page download link clicks without requiring URL copy-pasting!

const HOST_NAME = 'com.fetchr.downloader';

// Listen for browser download creations
chrome.downloads.onCreated.addListener((item) => {
  if (!item || !item.url) return;

  // Ignore data URIs or local file schemes
  if (item.url.startsWith('data:') || item.url.startsWith('file:')) return;

  console.log('⚡ Fetchr Intercepting Download:', item.url);

  // Cancel standard browser download
  chrome.downloads.cancel(item.id, () => {
    // Erase canceled download entry from browser history UI
    chrome.downloads.erase({ id: item.id });
  });

  // Connect to Fetchr Native Messaging Host binary (fetchr-extension)
  try {
    const port = chrome.runtime.connectNative(HOST_NAME);

    port.postMessage({
      action: 'add_download',
      url: item.url,
      filename: item.filename || null
    });

    port.onMessage.addListener((response) => {
      console.log('Fetchr Native Host Response:', response);
    });

    port.onDisconnect.addListener(() => {
      if (chrome.runtime.lastError) {
        console.warn('Native Host Disconnect / Not Found:', chrome.runtime.lastError.message);
      }
    });

    // Send native desktop notification
    chrome.notifications.create({
      type: 'basic',
      iconUrl: 'icon.png',
      title: 'Fetchr Download Manager',
      message: `Started high-speed download for ${item.filename || 'file'}`
    });
  } catch (err) {
    console.error('Failed to trigger Fetchr daemon:', err);
  }
});
