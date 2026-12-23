# SPDX-License-Identifier: GPL-3.0-or-later

include $(TOPDIR)/rules.mk

PKG_NAME:=hueter-agent
PKG_VERSION:=0.1.0
PKG_RELEASE:=1

PKG_LICENSE:=GPL-3.0-or-later
PKG_MAINTAINER:=Hueter Home <https://github.com/Ethanol-png/Huter-Home>

include $(INCLUDE_DIR)/package.mk

define Package/hueter-agent
  SECTION:=net
  CATEGORY:=Network
  TITLE:=Hueter Home agent
  URL:=https://github.com/Ethanol-png/Huter-Home
  # Scripts only, so one package fits every router.
  PKGARCH:=all
  DEPENDS:=+rpcd +rpcd-mod-ucode +rpcd-mod-file +uhttpd-mod-ubus +cgi-io \
	+ucode-mod-fs +ucode-mod-uci +ucode-mod-ubus +firewall4 +luci-base
endef

define Package/hueter-agent/description
  Lets the Hueter Home app manage this router: settings with an automatic
  way back, backups, a security check and pausing devices.
endef

define Package/hueter-agent/conffiles
/etc/config/hueter
/etc/config/hueter_block
/etc/config/hueter_family
endef

define Build/Compile
endef

define Package/hueter-agent/install
	$(CP) ./files/* $(1)/
	$(INSTALL_DATA) ../../bundle2uci/*.uc $(1)/usr/share/ucode/hueter/
endef

define Package/hueter-agent/postinst
#!/bin/sh
[ -n "$${IPKG_INSTROOT}" ] && exit 0
/etc/init.d/dnsmasq restart
/etc/init.d/firewall reload
# rpcd may be the one running this installation. Let it answer first.
( sleep 2; /etc/init.d/rpcd reload ) </dev/null >/dev/null 2>&1 &
exit 0
endef

define Package/hueter-agent/prerm
#!/bin/sh
[ -n "$${IPKG_INSTROOT}" ] && exit 0
/etc/init.d/hueter stop
/etc/init.d/hueter-family stop
uci -q delete firewall.hueteragent && uci commit firewall
rm -f /etc/uci-defaults/99-hueter-return
exit 0
endef

$(eval $(call BuildPackage,hueter-agent))
