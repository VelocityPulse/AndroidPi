#!/system/bin/sh
# Try the Samsung composite NCM sequence for 40 s, log everything, then restore mtp,adb.
G=/sys/kernel/config/usb_gadget/g1
A=/sys/class/android_usb/android0
L=/tmp/usbtest.log
{
echo "== before: UDC=$(cat $G/UDC) functions=$(cat $A/functions) enable=$(cat $A/enable)"; ls -l $G/configs/c.1 $G/functions
echo 0 > $A/enable; echo "enable0 rc=$?"
mkdir $G/functions/ncm.usb0; echo "mkdir rc=$?"
rm $G/configs/c.1/ffs.mtp $G/configs/c.1/ffs.adb
ln -s $G/functions/ncm.usb0 $G/configs/c.1/ncm.usb0; echo "ln rc=$?"
echo 0x6860 > $G/idProduct
echo ncm > $A/functions; echo "functions rc=$? -> $(cat $A/functions)"
echo 13600000.dwc3 > $G/UDC; echo "udc rc=$? -> $(cat $G/UDC)"
echo 1 > $A/enable; echo "enable1 rc=$? -> $(cat $A/enable)"
IF=$(cat $G/functions/ncm.usb0/ifname); echo "ifname=$IF"
ifconfig $IF 172.16.42.1 netmask 255.255.255.0 up; echo "ifconfig rc=$?"
sleep 2; ifconfig $IF
dmesg | grep -i "usb\|gadget\|ncm" | tail -25
sleep 38
echo "== restore"
ifconfig $IF
echo 0 > $A/enable
rm $G/configs/c.1/ncm.usb0
ln -s $G/functions/ffs.mtp $G/configs/c.1/ffs.mtp
ln -s $G/functions/ffs.adb $G/configs/c.1/ffs.adb
echo mtp,adb > $A/functions
echo 13600000.dwc3 > $G/UDC
echo 1 > $A/enable
echo "restored: $(cat $A/functions) $(cat $A/enable)"
} > $L 2>&1
