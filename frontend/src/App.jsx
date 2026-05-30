// src/App.jsx

import { useState, useEffect, useRef } from 'react';

function App() {
  // ==========================================
  // STATES (Variables)
  // ==========================================
  const [messages, setMessages] = useState([]); 
  const [input, setInput] = useState('');       
  const [username, setUsername] = useState(''); 
  const [targetUser, setTargetUser] = useState(''); // Private message / Call ke liye
  const [selectedImage, setSelectedImage] = useState(null); 
  const [isRecording, setIsRecording] = useState(false);
  const [typingUsers, setTypingUsers] = useState({}); 

  // ==========================================
  // REFS (Background Memory)
  // ==========================================
  const ws = useRef(null);
  const mediaRecorderRef = useRef(null);
  const audioChunksRef = useRef([]);
  const typingTimeoutRef = useRef(null);
  
  // WebRTC Refs
  const localVideoRef = useRef(null);
  const remoteVideoRef = useRef(null);
  const peerConnectionRef = useRef(null);
  
  // React trick: Username ko onmessage mein use karne ke liye ref chahiye hota hai
  const usernameRef = useRef(username);
  useEffect(() => { usernameRef.current = username; }, [username]);

  const rtcConfig = { iceServers: [{ urls: 'stun:stun.l.google.com:19302' }] };

  // ==========================================
  // WEBSOCKET CONNECTION
  // ==========================================
  useEffect(() => {
    ws.current = new WebSocket('ws://localhost:3000/ws');
    
    ws.current.onopen = () => {
      console.log('Connected to Server!');
      const myName = prompt("Please enter your name to connect:");
      setUsername(myName);
      
      // Registration message
      ws.current.send(JSON.stringify({
        sender: myName,
        content: "Registered",
      }));
    };
    
    ws.current.onmessage = async (event) => {
      const incomingMessage = JSON.parse(event.data);
      
      // 1. WEBRTC SIGNAL RECEIVER
      if (incomingMessage.webrtc_type) {
        const data = JSON.parse(incomingMessage.webrtc_data);

        if (incomingMessage.webrtc_type === "offer") {
          console.log("Call aa rahi hai:", incomingMessage.sender);
          createPeerConnection(incomingMessage.sender);
          await peerConnectionRef.current.setRemoteDescription(new RTCSessionDescription(data));
          
          const answer = await peerConnectionRef.current.createAnswer();
          await peerConnectionRef.current.setLocalDescription(answer);
          
          ws.current.send(JSON.stringify({
            sender: usernameRef.current,
            target_user: incomingMessage.sender,
            content: "",
            webrtc_type: "answer",
            webrtc_data: JSON.stringify(answer)
          }));
        } 
        else if (incomingMessage.webrtc_type === "answer") {
          await peerConnectionRef.current.setRemoteDescription(new RTCSessionDescription(data));
        } 
        else if (incomingMessage.webrtc_type === "ice") {
          await peerConnectionRef.current.addIceCandidate(new RTCIceCandidate(data));
        }
        return; // WebRTC message screen par mat dikhao
      }

      // 2. TYPING SIGNAL RECEIVER
      if (incomingMessage.is_typing !== undefined && incomingMessage.is_typing !== null) {
        setTypingUsers((prev) => ({
          ...prev,
          [incomingMessage.sender]: incomingMessage.is_typing
        }));
        return;
      }

      // 3. NORMAL CHAT MESSAGE
      setMessages((prev) => [...prev, incomingMessage]);
    };

    return () => ws.current.close();
  }, []);

  // ==========================================
  // MULTIMEDIA FUNCTIONS
  // ==========================================
  const handleImageChange = (e) => {
    const file = e.target.files[0];
    if (file) {
      const reader = new FileReader();
      reader.onloadend = () => setSelectedImage(reader.result);
      reader.readAsDataURL(file);
    }
  };

  const startRecording = async () => {
    try {
      const stream = await navigator.mediaDevices.getUserMedia({ audio: true });
      const mediaRecorder = new MediaRecorder(stream);
      mediaRecorderRef.current = mediaRecorder;
      audioChunksRef.current = [];

      mediaRecorder.ondataavailable = (e) => {
        if (e.data.size > 0) audioChunksRef.current.push(e.data);
      };

      mediaRecorder.onstop = () => {
        const audioBlob = new Blob(audioChunksRef.current, { type: 'audio/webm' });
        const reader = new FileReader();
        reader.onloadend = () => {
          const base64Audio = reader.result;
          ws.current.send(JSON.stringify({
            sender: username,
            target_user: targetUser.trim() !== '' ? targetUser : null,
            content: "🎤 Voice Note",
            base64_audio: base64Audio
          }));
        };
        reader.readAsDataURL(audioBlob);
      };

      mediaRecorder.start();
      setIsRecording(true);
    } catch (err) {
      alert("Microphone permission denied!");
    }
  };

  const stopRecording = () => {
    if (mediaRecorderRef.current) {
      mediaRecorderRef.current.stop();
      setIsRecording(false);
    }
  };

  // ==========================================
  // WEBRTC FUNCTIONS (VIDEO CALL)
  // ==========================================
  const createPeerConnection = (target) => {
    peerConnectionRef.current = new RTCPeerConnection(rtcConfig);

    peerConnectionRef.current.onicecandidate = (event) => {
      if (event.candidate) {
        ws.current.send(JSON.stringify({
          sender: username,
          target_user: target,
          content: "",
          webrtc_type: "ice",
          webrtc_data: JSON.stringify(event.candidate)
        }));
      }
    };

    peerConnectionRef.current.ontrack = (event) => {
      remoteVideoRef.current.srcObject = event.streams[0];
    };
  };

  const startVideoCall = async () => {
    if (!targetUser) return alert("Pehle Target User ka naam likhein!");
    
    createPeerConnection(targetUser);

    const stream = await navigator.mediaDevices.getUserMedia({ video: true, audio: true });
    localVideoRef.current.srcObject = stream;
    stream.getTracks().forEach(track => peerConnectionRef.current.addTrack(track, stream));

    const offer = await peerConnectionRef.current.createOffer();
    await peerConnectionRef.current.setLocalDescription(offer);

    ws.current.send(JSON.stringify({
      sender: username,
      target_user: targetUser,
      content: "",
      webrtc_type: "offer",
      webrtc_data: JSON.stringify(offer)
    }));
  };

  // ==========================================
  // TEXT CHAT FUNCTIONS
  // ==========================================
  const handleInputChange = (e) => {
    setInput(e.target.value);

    if (username.trim() !== '' && ws.current) {
      ws.current.send(JSON.stringify({ sender: username, target_user: targetUser !== '' ? targetUser : null, content: "", is_typing: true }));
      if (typingTimeoutRef.current) clearTimeout(typingTimeoutRef.current);
      typingTimeoutRef.current = setTimeout(() => {
        ws.current.send(JSON.stringify({ sender: username, target_user: targetUser !== '' ? targetUser : null, content: "", is_typing: false }));
      }, 2000);
    }
  };

  const sendMessage = () => {
    if ((input.trim() !== '' || selectedImage) && username.trim() !== '' && ws.current) {
      const messageData = {
        sender: username,
        target_user: targetUser.trim() !== '' ? targetUser : null,
        content: input,
        base64_image: selectedImage 
      };
      ws.current.send(JSON.stringify(messageData)); 
      ws.current.send(JSON.stringify({ sender: username, target_user: targetUser !== '' ? targetUser : null, content: "", is_typing: false }));

      setInput(''); 
      setSelectedImage(null); 
      document.getElementById('image-input').value = "";
    }
  };

  const typingFriends = Object.keys(typingUsers).filter(name => typingUsers[name] === true && name !== username);

  // ==========================================
  // UI RENDER
  // ==========================================
  return (
    <div style={{ padding: '20px', fontFamily: 'Arial', maxWidth: '800px', margin: '0 auto' }}>
      <h2 style={{ textAlign: 'center', color: '#2c3e50' }}>Harvard Multimedia Chat</h2>
      
      {/* Target User Input */}
      <div style={{ marginBottom: '15px', display: 'flex', gap: '10px' }}>
        <input 
          type="text" value={targetUser} onChange={(e) => setTargetUser(e.target.value)} 
          placeholder="Target User (Private Message / Call)..."
          style={{ padding: '10px', flex: 1, borderRadius: '5px', border: '1px solid #ccc' }}
        />
        <button onClick={startVideoCall} style={{ padding: '10px', backgroundColor: '#e67e22', color: 'white', border: 'none', borderRadius: '5px', cursor: 'pointer' }}>
          📹 Video Call
        </button>
      </div>

      {/* Video Calling UI */}
      <div style={{ display: 'flex', gap: '10px', marginBottom: '15px' }}>
        <div style={{ flex: 1, backgroundColor: '#000', borderRadius: '10px', overflow: 'hidden' }}>
          <h4 style={{ color: 'white', textAlign: 'center', margin: '5px 0' }}>Meri Video</h4>
          <video ref={localVideoRef} autoPlay muted style={{ width: '100%', height: '200px', objectFit: 'cover' }}></video>
        </div>
        <div style={{ flex: 1, backgroundColor: '#000', borderRadius: '10px', overflow: 'hidden' }}>
          <h4 style={{ color: 'white', textAlign: 'center', margin: '5px 0' }}>Dost Ki Video</h4>
          <video ref={remoteVideoRef} autoPlay style={{ width: '100%', height: '200px', objectFit: 'cover' }}></video>
        </div>
      </div>

      {/* Chat Box */}
      <div style={{ height: '300px', border: '2px solid #34495e', borderRadius: '10px', overflowY: 'scroll', padding: '15px', marginBottom: '5px', backgroundColor: '#ecf0f1' }}>
        {messages.map((msg, index) => (
          <div key={index} style={{ margin: '10px 0', padding: '10px', backgroundColor: 'white', borderRadius: '8px', boxShadow: '0 2px 4px rgba(0,0,0,0.1)' }}>
            <strong style={{ color: '#2980b9' }}>{msg.sender}: </strong> 
            <span>{msg.content}</span>
            {msg.image_url && ( <div style={{ marginTop: '10px' }}> <img src={`http://localhost:3000${msg.image_url}`} alt="sent attachment" style={{ maxWidth: '100%', maxHeight: '200px', borderRadius: '5px' }} /> </div> )}
            {msg.audio_url && ( <div style={{ marginTop: '10px' }}> <audio controls src={`http://localhost:3000${msg.audio_url}`} style={{ width: '100%' }}></audio> </div> )}
          </div>
        ))}
      </div>

      {/* Typing Indicator */}
      <div style={{ height: '20px', fontStyle: 'italic', color: '#7f8c8d', marginBottom: '10px' }}>
        {typingFriends.length > 0 ? `${typingFriends.join(', ')} is typing...` : ''}
      </div>

      {/* Controls */}
      <div style={{ display: 'flex', flexDirection: 'column', gap: '10px' }}>
        <input id="image-input" type="file" accept="image/*" onChange={handleImageChange} />
        <div style={{ display: 'flex', gap: '10px' }}>
          <input 
            type="text" value={input} onChange={handleInputChange} 
            placeholder="Type a message..." style={{ flex: 1, padding: '10px', borderRadius: '5px', border: '1px solid #ccc' }}
          />
          <button onClick={sendMessage} style={{ padding: '10px 20px', backgroundColor: '#27ae60', color: 'white', border: 'none', borderRadius: '5px', cursor: 'pointer' }}>
            Send
          </button>
          <button 
            onMouseDown={startRecording} onMouseUp={stopRecording}
            style={{ padding: '10px 20px', backgroundColor: isRecording ? '#e74c3c' : '#3498db', color: 'white', border: 'none', borderRadius: '5px', cursor: 'pointer' }}
          >
            {isRecording ? 'Recording...' : '🎤 Hold to Record'}
          </button>
        </div>
      </div>
    </div>
  );
}

export default App;