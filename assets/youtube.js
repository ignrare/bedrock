(() => {
    const installed = Symbol.for('bedrock.youtube.filter');
    if (window[installed]) return;
    window[installed] = true;

    function clean(player) {
        if (player && typeof player === 'object' &&
            (player.videoDetails || player.playabilityStatus || player.streamingData)) {
            for (const key of ['adPlacements', 'playerAds', 'adSlots', 'adBreakHeartbeatParams']) {
                if (Object.hasOwn(player, key)) Reflect.deleteProperty(player, key);
            }
        }
        return player;
    }

    const key = 'ytInitialPlayerResponse';
    let initial = clean(window[key]);
    const descriptor = Object.getOwnPropertyDescriptor(window, key);
    if (!descriptor || (descriptor.configurable && descriptor.writable)) {
        Object.defineProperty(window, key, {
            configurable: true, enumerable: true,
            get: () => initial,
            set: value => { initial = clean(value); }
        });
    }

    const parse = JSON.parse;
    JSON.parse = function (text, reviver) {
        const value = Reflect.apply(parse, this, arguments);
        return value?.videoDetails || value?.playabilityStatus ? clean(value) : value;
    };
    const json = Response.prototype.json;
    Response.prototype.json = function () {
        const value = Reflect.apply(json, this, arguments);
        return this.url.includes('/youtubei/v1/player?') || this.url.endsWith('/youtubei/v1/player')
            ? value.then(clean) : value;
    };

    function installStyle() {
        const style = document.createElement('style');
        style.textContent = `
            ytd-ad-slot-renderer, ytd-display-ad-renderer, ytd-in-feed-ad-layout-renderer,
            ytd-promoted-video-renderer, ytd-promoted-sparkles-web-renderer,
            ytd-banner-promo-renderer, ytd-companion-slot-renderer, ytd-player-legacy-desktop-watch-ads-renderer,
            ytd-rich-item-renderer:has(ytd-ad-slot-renderer), ytm-promoted-sparkles-web-renderer,
            #masthead-ad, #player-ads, #panels ytd-ads-engagement-panel-content-renderer,
            .ytp-ad-overlay-container, .ytp-ad-image-overlay { display: none !important; }
        `;
        (document.head || document.documentElement).append(style);
    }
    if (document.documentElement) installStyle();
    else document.addEventListener('DOMContentLoaded', installStyle, {once:true});
})();
