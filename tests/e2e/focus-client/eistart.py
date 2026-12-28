#!/usr/bin/python3 -I
# start eiinj connected to nested KWin EIS; usage: eistart.py FIFO ; runs until FIFO writer closes
import sys, os, subprocess
# the session bus must be the sandbox's own, never the user's (r23-FK-5)
a=os.environ.get('DBUS_SESSION_BUS_ADDRESS','')
if not a or '/run/user/' in a or os.path.exists('/run/dbus/system_bus_socket'):
    print('eistart.py: the session bus is not the sandbox own, or the system bus is reachable',file=sys.stderr); sys.exit(3)
import gi; gi.require_version('Gio','2.0'); from gi.repository import Gio, GLib
bus=Gio.bus_get_sync(Gio.BusType.SESSION,None)
res,fds=bus.call_with_unix_fd_list_sync('org.kde.KWin','/org/kde/KWin/EIS/RemoteDesktop','org.kde.KWin.EIS.RemoteDesktop','connectToEIS',GLib.Variant('(i)',(3,)),GLib.VariantType('(hi)'),Gio.DBusCallFlags.NONE,5000,None,None)
fd=fds.get(res.unpack()[0]); print('eis fd',fd,'cookie',res.unpack()[1],file=sys.stderr)
os.set_inheritable(fd,True)
subprocess.run([os.path.dirname(os.path.abspath(__file__))+'/eiinj',str(fd)],stdin=open(sys.argv[1]),pass_fds=[fd])
