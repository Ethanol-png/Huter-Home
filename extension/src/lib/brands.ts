/**
 * Well-known names that phishing sites copy, with the addresses the real owners use.
 *
 * `labels` are the names to protect. `sites` are official, the first one being where to send
 * people. `commonWord` marks names that are also ordinary words or short, where a near miss is
 * usually innocent, so only the strongest checks apply.
 */
export interface Brand {
  name: string;
  labels: readonly string[];
  sites: readonly string[];
  commonWord?: boolean;
}

const brand = (name: string, labels: string, sites: string, commonWord = false): Brand => ({
  name,
  labels: labels.split(' '),
  sites: sites.split(' '),
  ...(commonWord ? { commonWord } : {}),
});

export const BRANDS: readonly Brand[] = [
  // Payments and crypto
  brand('PayPal', 'paypal', 'paypal.com paypal.me paypalobjects.com paypal-community.com paypal-corp.com'),
  brand('PayPay', 'paypay', 'paypay.ne.jp paypay-bank.co.jp paypay-card.co.jp paypay-corp.co.jp', true),
  brand('Stripe', 'stripe', 'stripe.com stripe.network stripe.dev', true),
  brand('Wise', 'wise', 'wise.com transferwise.com', true),
  brand('Revolut', 'revolut', 'revolut.com revolut.me'),
  brand('Klarna', 'klarna', 'klarna.com klarna.de klarna.net klarnaservices.com'),
  brand('Afterpay', 'afterpay', 'afterpay.com afterpay.com.au clearpay.co.uk'),
  brand('Western Union', 'westernunion', 'westernunion.com'),
  brand('MoneyGram', 'moneygram', 'moneygram.com'),
  brand('Venmo', 'venmo', 'venmo.com'),
  brand('Cash App', 'cashapp', 'cash.app cashapp.com'),
  brand('Coinbase', 'coinbase', 'coinbase.com'),
  brand('Binance', 'binance', 'binance.com binance.us binance.org binance.vision'),
  brand('Kraken', 'kraken', 'kraken.com', true),
  brand('Crypto.com', 'cryptocom', 'crypto.com'),
  brand('MetaMask', 'metamask', 'metamask.io'),
  brand('Ledger', 'ledger', 'ledger.com ledgerwallet.com', true),
  brand('Trezor', 'trezor', 'trezor.io'),
  brand('Trust Wallet', 'trustwallet', 'trustwallet.com'),
  brand('Visa', 'visa', 'visa.com visa.com.au visa.co.uk visa.de', true),
  brand('Mastercard', 'mastercard', 'mastercard.com mastercard.us mastercard.com.au mastercard.co.uk mastercard.de'),
  brand('American Express', 'americanexpress amex', 'americanexpress.com amex.com aexp-static.com'),

  // Accounts, mail and work
  brand('Google', 'google gmail', 'google.com gmail.com googlemail.com google.dev google.org youtube.com goo.gl g.co withgoogle.com googleblog.com google.com.au google.co.uk google.de google.fr google.ca google.co.in google.co.jp google.com.br google.es google.it google.nl google.pl google.at google.ch google.be google.se google.no google.dk google.fi google.ie google.pt google.cz google.gr google.hu google.ro google.com.mx google.com.ar google.com.tr google.com.hk google.com.sg google.com.tw google.co.kr google.co.nz google.co.za google.co.id google.co.th google.com.vn google.com.ph google.com.my google.com.ua google.com.sa google.ae google.co.il google.com.eg google.com.pk google.com.bd google.com.ng google.cl google.com.co google.com.pe google.sk google.bg google.hr google.rs google.lt google.lv google.ee google.si google.cf google.ga google.ml google.tk'),
  brand('Microsoft', 'microsoft office365 microsoftonline', 'microsoft.com microsoftonline.com office.com office365.com live.com outlook.com windows.com windows.net microsoft365.com msn.com bing.com azure.com sharepoint.com onedrive.com skype.com xbox.com microsoftedge.com msauth.net msftauth.net visualstudio.com microsoft.net microsoftstore.com microsoftonline.cn microsoftonline.us'),
  brand('Outlook', 'outlook', 'outlook.com office.com live.com outlook.de outlook.fr outlook.es outlook.jp', true),
  brand('Apple', 'apple icloud appleid', 'apple.com icloud.com me.com mzstatic.com apple.co apple-cloudkit.com icloud.com.cn apple.com.cn', true),
  brand('iCloud', 'icloud', 'icloud.com apple.com icloud.com.cn me.com'),
  brand('Yahoo', 'yahoo', 'yahoo.com yahoo.co.jp yahoo.net yahoo.co.uk yahoo.de yahoo.fr yahoo.com.au yahooinc.com yimg.com ymail.com'),
  brand('Proton', 'protonmail', 'proton.me protonmail.com protonvpn.com pm.me'),
  brand('Dropbox', 'dropbox', 'dropbox.com dropboxusercontent.com dropbox.tech dropboxstatic.com'),
  brand('DocuSign', 'docusign', 'docusign.com docusign.net docusign.com.au docusign.co.uk docusign.de docusign.ca docusign.fr'),
  brand('Adobe', 'adobe', 'adobe.com adobe.io adobelogin.com typekit.com typekit.net behance.net', true),
  brand('GitHub', 'github', 'github.com github.io githubusercontent.com githubassets.com github.dev github.blog githubstatus.com githubcopilot.com github.community'),
  brand('GitLab', 'gitlab', 'gitlab.com gitlab.io gitlab.net'),
  brand('Atlassian', 'atlassian', 'atlassian.com atlassian.net atl-paas.net bitbucket.org trello.com jira.com'),
  brand('Slack', 'slack', 'slack.com slack-edge.com slackhq.com', true),
  brand('Zoom', 'zoom', 'zoom.us zoom.com zoom.com.cn zoomgov.com', true),
  brand('Salesforce', 'salesforce', 'salesforce.com force.com salesforce-sites.com'),
  brand('Cloudflare', 'cloudflare', 'cloudflare.com cloudflare.net cloudflare.dev cloudflarestatus.com cloudflare-dns.com cloudflareinsights.com workers.dev pages.dev'),
  brand('GoDaddy', 'godaddy', 'godaddy.com godaddysites.com'),
  brand('Bitwarden', 'bitwarden', 'bitwarden.com bitwarden.eu bitwarden.net'),
  brand('1Password', '1password', '1password.com 1password.eu 1password.ca 1passwordservices.com'),
  brand('LastPass', 'lastpass', 'lastpass.com lastpass.eu'),
  brand('OpenAI', 'openai chatgpt', 'openai.com chatgpt.com oaistatic.com oaiusercontent.com'),
  brand('Claude', 'anthropic', 'anthropic.com claude.ai claude.com'),

  // Social and messaging
  brand('Facebook', 'facebook', 'facebook.com fb.com fbcdn.net facebook.net fb.me meta.com messenger.com facebookmail.com facebookblueprint.com'),
  brand('Messenger', 'messenger', 'messenger.com facebook.com', true),
  brand('Instagram', 'instagram', 'instagram.com cdninstagram.com ig.me threads.net threads.com'),
  brand('WhatsApp', 'whatsapp', 'whatsapp.com whatsapp.net wa.me'),
  brand('Telegram', 'telegram', 'telegram.org telegram.me t.me telegram.dog web.telegram.org telegra.ph'),
  brand('Discord', 'discord', 'discord.com discord.gg discordapp.com discordapp.net discord.media discordstatus.com discord.dev'),
  brand('TikTok', 'tiktok', 'tiktok.com tiktokv.com tiktokcdn.com tiktokshop.com tiktokv.eu tiktokv.us tiktokw.eu tiktokw.us'),
  brand('Snapchat', 'snapchat', 'snapchat.com snap.com'),
  brand('LinkedIn', 'linkedin', 'linkedin.com licdn.com lnkd.in linkedin.cn'),
  brand('X', 'twitter', 'x.com twitter.com t.co twimg.com'),
  brand('Reddit', 'reddit', 'reddit.com redd.it redditmedia.com redditstatic.com redditinc.com redditstatus.com reddithelp.com'),
  brand('Pinterest', 'pinterest', 'pinterest.com pinimg.com pin.it pinterest.com.au pinterest.co.uk pinterest.de pinterest.fr pinterest.ca pinterest.es pinterest.it pinterest.jp pinterest.com.mx pinterest.at pinterest.ch pinterest.ie pinterest.nz pinterest.pt pinterest.se pinterest.dk pinterest.cl pinterest.ph pinterest.co.kr'),

  // Shops, travel and streaming
  brand('Amazon', 'amazon', 'amazon.com amazon.com.au amazon.co.uk amazon.de amazon.fr amazon.it amazon.es amazon.ca amazon.in amazon.co.jp amazon.nl amazon.se amazon.pl amazon.com.mx amazon.com.br amazon.com.tr amazon.ae amazon.sa amazon.sg amazon.eg amazon.com.be amazon.ie amazon.co.za amazon.cn amazonaws.com aws.amazon.com amazon.jobs amazonpay.com media-amazon.com ssl-images-amazon.com amazon.science amazonses.com amzn.to amazon.dev a2z.com aboutamazon.com primevideo.com payments-amazon.com'),
  brand('eBay', 'ebay', 'ebay.com ebay.com.au ebay.co.uk ebay.de ebay.fr ebay.it ebay.es ebay.ca ebay.nl ebay.at ebay.ch ebay.ie ebay.pl ebay.be ebay.com.hk ebay.com.sg ebay.com.my ebay.ph ebaystatic.com ebayimg.com ebayinc.com', true),
  brand('AliExpress', 'aliexpress', 'aliexpress.com aliexpress.us aliexpress.ru'),
  brand('Walmart', 'walmart', 'walmart.com walmart.ca walmart.com.mx walmartimages.com walmart.org wal-mart.com'),
  brand('Etsy', 'etsy', 'etsy.com etsystatic.com', true),
  brand('Shopify', 'shopify', 'shopify.com myshopify.com shopifycdn.com shopify.dev shopifysvc.com shop.app'),
  brand('Booking.com', 'booking', 'booking.com bstatic.com', true),
  brand('Airbnb', 'airbnb', 'airbnb.com airbnb.com.au airbnb.co.uk airbnb.de airbnb.fr airbnb.it airbnb.es airbnb.ca airbnb.co.in airbnb.nl airbnb.com.br airbnb.mx airbnb.jp airbnb.co.kr airbnb.ch airbnb.at airbnb.ie airbnb.be airbnb.pt airbnb.pl airbnb.se airbnb.dk airbnb.no airbnb.fi airbnb.co.nz airbnb.com.sg airbnb.com.hk airbnb.com.my airbnb.co.id airbnb.org muscache.com'),
  brand('Netflix', 'netflix', 'netflix.com netflix.net nflxext.com nflximg.com nflxvideo.net fast.com netflix.shop'),
  brand('Spotify', 'spotify', 'spotify.com spotify.link scdn.co spotifycdn.com spotify.design byspotify.com'),
  brand('Disney+', 'disneyplus', 'disneyplus.com disney.com disney-plus.net'),
  brand('Steam', 'steamcommunity steampowered', 'steampowered.com steamcommunity.com steamstatic.com steamgames.com steam-chat.com valvesoftware.com'),
  brand('Roblox', 'roblox', 'roblox.com rbxcdn.com roblox.cn'),
  brand('Epic Games', 'epicgames', 'epicgames.com epicgames.dev unrealengine.com fortnite.com'),
  brand('PlayStation', 'playstation', 'playstation.com playstation.net sony.com'),
  brand('Nintendo', 'nintendo', 'nintendo.com nintendo.net nintendo.co.jp nintendo.co.uk nintendo.de nintendo.com.au nintendo.eu nintendo-europe.com'),

  // Parcels
  brand('DHL', 'dhl', 'dhl.com dhl.de dhl.co.uk dhl.com.au dhlparcel.nl dhl.fr dhl.it dhl.at', true),
  brand('FedEx', 'fedex', 'fedex.com fedex.com.cn'),
  brand('UPS', 'ups', 'ups.com', true),
  brand('USPS', 'usps', 'usps.com usps.gov'),
  brand('Royal Mail', 'royalmail', 'royalmail.com'),
  brand('Evri', 'evri', 'evri.com myhermes.co.uk', true),
  brand('DPD', 'dpd', 'dpd.com dpd.co.uk dpd.de dpd.fr dpdgroup.com dpdlocal.co.uk', true),
  brand('Hermes', 'myhermes', 'myhermes.de myhermes.co.uk hermesworld.com'),
  brand('Australia Post', 'auspost australiapost', 'auspost.com.au australiapost.com.au startrack.com.au'),

  // Banks and government: Australia
  brand('CommBank', 'commbank netbank', 'commbank.com.au commbank.com netbank.com.au'),
  brand('NAB', 'nab', 'nab.com.au nabtrade.com.au', true),
  brand('Westpac', 'westpac', 'westpac.com.au westpac.co.nz westpacgroup.com.au'),
  brand('ANZ', 'anz', 'anz.com anz.com.au anz.co.nz', true),
  brand('Bendigo Bank', 'bendigobank', 'bendigobank.com.au'),
  brand('St.George', 'stgeorge', 'stgeorge.com.au', true),
  brand('Macquarie', 'macquarie', 'macquarie.com macquarie.com.au'),
  brand('myGov', 'mygov', 'my.gov.au mygov.au', true),
  brand('Telstra', 'telstra', 'telstra.com telstra.com.au telstra.net'),
  brand('Optus', 'optus', 'optus.com.au optusnet.com.au'),
  brand('Linkt', 'linkt', 'linkt.com.au', true),

  // Banks and government: UK, Europe, North America
  brand('Barclays', 'barclays', 'barclays.co.uk barclays.com barclaycard.co.uk barclaycardus.com barclays.in'),
  brand('HSBC', 'hsbc', 'hsbc.com hsbc.co.uk hsbc.com.hk hsbc.com.au hsbc.fr hsbc.ca hsbc.com.sg hsbc.co.in us.hsbc.com hsbc.com.cn hsbc.com.my hsbc.ae hsbc.com.tw hsbc.com.mx hsbc.com.vn hsbcnet.com'),
  brand('Lloyds Bank', 'lloydsbank', 'lloydsbank.com lloydsbank.co.uk lloydsbankinggroup.com'),
  brand('NatWest', 'natwest', 'natwest.com natwestgroup.com natwestinternational.com'),
  brand('Santander', 'santander', 'santander.com santander.co.uk santander.es santander.com.br santander.de santander.pl santander.pt santanderbank.com santander.com.mx santander.cl santander.com.ar santanderconsumerusa.com'),
  brand('Monzo', 'monzo', 'monzo.com monzo.me'),
  brand('GOV.UK', 'hmrc', 'gov.uk hmrc.gov.uk'),
  brand('Sparkasse', 'sparkasse', 'sparkasse.de sparkasse.at'),
  brand('Volksbank', 'volksbank', 'volksbank.de vr.de volksbank.at'),
  brand('Deutsche Bank', 'deutschebank', 'deutsche-bank.de db.com deutschebank.co.in'),
  brand('Commerzbank', 'commerzbank', 'commerzbank.de commerzbank.com'),
  brand('Postbank', 'postbank', 'postbank.de postbank.bg'),
  brand('N26', 'n26', 'n26.com', true),
  brand('ING', 'ing', 'ing.com ing.de ing.nl ing.com.au ing.be ing.pl ing.ro ing.es ing.it', true),
  brand('BNP Paribas', 'bnpparibas', 'bnpparibas.com bnpparibas.net group.bnpparibas mabanque.bnpparibas bnpparibas.fr bnpparibasfortis.be bnpparibas.pl'),
  brand('Rabobank', 'rabobank', 'rabobank.nl rabobank.com rabobank.com.au'),
  brand('ABN AMRO', 'abnamro', 'abnamro.nl abnamro.com'),
  brand('Chase', 'chase jpmorganchase', 'chase.com jpmorganchase.com jpmorgan.com chase.co.uk', true),
  brand('Bank of America', 'bankofamerica', 'bankofamerica.com bofa.com bac.com ml.com'),
  brand('Wells Fargo', 'wellsfargo', 'wellsfargo.com wf.com wellsfargoadvisors.com'),
  brand('Citi', 'citibank', 'citi.com citibank.com citibankonline.com citigroup.com citibank.co.in citibank.com.hk citibank.com.sg'),
  brand('Capital One', 'capitalone', 'capitalone.com capitalone.co.uk capitalone.ca'),
  brand('Navy Federal', 'navyfederal', 'navyfederal.org'),
  brand('Interac', 'interac', 'interac.ca'),
  brand('Scotiabank', 'scotiabank', 'scotiabank.com scotiabank.com.mx scotiabank.cl scotiabank.com.pe'),
  brand('Canada Post', 'canadapost', 'canadapost.ca canadapost-postescanada.ca canadapost.com'),

  // Security products that fake alerts imitate
  brand('McAfee', 'mcafee', 'mcafee.com'),
  brand('Norton', 'norton', 'norton.com nortonlifelock.com', true),
];

/**
 * Other well-known sites whose own names happen to resemble one of the above.
 * binance.info and interac-id.ca may belong to the brands themselves. Nobody confirmed that, so
 * they get neither a tick nor a warning.
 */
export const NOT_COPIES: readonly string[] = `
  1cloud.ru ausport.gov.au binance.info citicbank.cn citicbank.com interac-id.ca klara.com nedbank.co.za openei.org revolt.tv
  secure-hotel-booking.com telegraf.com.ua telegraf.rs twister.porn`
  .trim()
  .split(/\s+/);
